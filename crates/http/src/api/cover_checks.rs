use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest as _, Sha256};
use wordperch_content::cover::check_file;
use wordperch_content::helper::{Helper, HelperError};
use wordperch_core::language::Language;
use wordperch_folders_api::NATIVE;
use wordperch_jobs_api::kinds::{COVER_CHECK, Kind, WHOLE_COVERS};
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::client::{Adapt as _, Client};
use wordperch_kavita_api::cover::Cover;
use wordperch_library_api::catalog::query::{Listed, Scope, View};
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_library_api::cover_checks::{CoverChecks as _, Due, Judged, Printed, Seen, judged_anew};
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, Result, now};

use super::catalog::native;
use super::catalog_sync::{Reach, signed_out, with_upstream};
use super::prepare::temp;
use super::{Api, diagnostics, whole_covers};
use crate::Services;

const AT_ONCE: usize = 4;
const PER_ROUND: usize = 32;
const MOST_UNREACHABLE: usize = 12;
const KEPT_AT_ONCE: usize = 100;

#[derive(Debug)]
pub(super) enum Ended {
    Failed(&'static str),
    Superseded,
}

impl From<Error> for Ended {
    fn from(error: Error) -> Self {
        tracing::warn!(%error, "The covers could not be checked");
        Self::Failed("unexpected_error")
    }
}

impl From<Reach> for Ended {
    fn from(reach: Reach) -> Self {
        Self::Failed(match reach {
            Reach::Reader => "reader_signed_out",
            Reach::Library(_) => "library_unreachable",
            Reach::Unexpected => "unexpected_error",
        })
    }
}

pub(super) fn view_of(connection: &str, principal: &str, sections: &[String], age: Option<AgeLimit>) -> View {
    View {
        sources: vec![Scope {
            connection: connection.to_owned(),
            sections: sections.to_vec(),
            age,
            listed: age.map(|limit| Listed {
                reader: principal.to_owned(),
                limit,
            }),
        }],
        by_key: false,
    }
}

pub(super) async fn queue<S: Services>(api: &Arc<Api<S>>, connection: &str, principal: &str, view: View) {
    if api.prepare.helper.is_none() {
        return;
    }
    let (p, subject) = (principal.to_owned(), format!("{connection}/{principal}"));
    let Ok(id) = wordperch_store::uuid() else { return };
    let queued = api
        .db(move |store| {
            let wanted = store.read(|db| {
                Ok::<_, Error>(
                    S::Jobs::open_state(db, COVER_CHECK.id, &subject)?.is_none()
                        && !S::LibraryCoverChecks::due(db, &view, None, 1, now())?.is_empty(),
                )
            })?;
            if wanted {
                let job = Submission {
                    id: &id,
                    kind: COVER_CHECK.id,
                    subject: &subject,
                    title: titles::check_covers(Language::English),
                    principal: Some(&p),
                };
                store.write(|tx| Ok::<_, Error>(S::Jobs::submit(tx, job, now())?))?;
            }
            Ok(())
        })
        .await;
    if let Err(error) = queued {
        tracing::warn!(%error, "The covers could not be queued for checking");
    }
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let covers = api.prepare.dirs.covers();
    let emptied = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(covers));
    work(api, &COVER_CHECK, Some(emptied));
    work(api, &WHOLE_COVERS, None);
}

fn work<S: Services>(
    api: &Arc<Api<S>>,
    kind: &'static Kind,
    first: Option<tokio::task::JoinHandle<std::io::Result<()>>>,
) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let share = Share {
            kind: kind.id,
            prefix: "",
        };
        if let Some(first) = first {
            drop(first.await);
        }
        api.queue.started().await;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let waiting = api.db(move |store| store.read(|db| Ok(S::Jobs::waiting(db, share)?)));
            if !waiting.await.unwrap_or(false) {
                continue;
            }
            let Ok(token) = wordperch_crypto::tokens::secret_token() else {
                continue;
            };
            let token = token[..32].to_owned();
            let claimed = api
                .db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, share, &token, now())?)))
                .await;
            if let Ok(Some(run)) = claimed {
                launch(&api, kind, run).await;
            }
        }
    });
}

async fn launch<S: Services>(api: &Arc<Api<S>>, kind: &'static Kind, run: Run) {
    let checked = if kind.id == WHOLE_COVERS.id {
        diagnostics::job(kind.id, whole_covers::fetch_all(api, &run), |_| None).await
    } else {
        diagnostics::job(kind.id, check_and_compare(api, &run), |_| None).await
    };
    let written = api
        .db(move |store| {
            store.write(|tx| {
                match checked {
                    Ok(()) => S::Jobs::finish(tx, &run, "done", None, now())?,
                    Err(Ended::Failed(_)) if signed_out::<S>(tx, &run)? => {
                        S::Jobs::finish(tx, &run, "cancelled", None, now())?;
                    }
                    Err(Ended::Failed(reason)) => S::Jobs::finish(tx, &run, "failed", Some(reason), now())?,
                    Err(Ended::Superseded) => S::Jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "The end of a job about covers could not be recorded");
    }
}

#[derive(Debug, Default)]
pub(super) struct Comparing {
    turn: tokio::sync::Mutex<()>,
    wanted: AtomicBool,
}

pub(super) async fn judged<S: Services>(
    api: &Arc<Api<S>>,
    judge: impl FnOnce(Vec<Printed>) -> Vec<Judged> + Send + 'static,
) -> Result<Vec<Judged>> {
    let printed = api
        .db(|store| store.read(|db| Ok(S::LibraryCoverChecks::printed(db)?)))
        .await?;
    tokio::task::spawn_blocking(move || judge(printed))
        .await
        .map_err(|_| Error::Internal("the covers could not be compared"))
}

pub(super) async fn compare<S: Services>(api: &Arc<Api<S>>) -> Result<()> {
    compare_by(api, judged_anew).await
}

pub(super) async fn compare_by<S: Services>(
    api: &Arc<Api<S>>,
    judge: impl FnOnce(Vec<Printed>) -> Vec<Judged> + Send + 'static,
) -> Result<()> {
    let comparing = &api.prepare.comparing;
    comparing.wanted.store(true, Ordering::SeqCst);
    let _turn = comparing.turn.lock().await;
    if !comparing.wanted.swap(false, Ordering::SeqCst) {
        return Ok(());
    }
    let compared = compare_now(api, judge).await;
    if compared.is_err() {
        comparing.wanted.store(true, Ordering::SeqCst);
    }
    compared
}

async fn compare_now<S: Services>(
    api: &Arc<Api<S>>,
    judge: impl FnOnce(Vec<Printed>) -> Vec<Judged> + Send + 'static,
) -> Result<()> {
    let judged = judged(api, judge).await?;
    keep_judged(api, judged).await
}

pub(super) async fn keep_judged<S: Services>(api: &Arc<Api<S>>, judged: Vec<Judged>) -> Result<()> {
    api.db(move |store| {
        for some in judged.chunks(KEPT_AT_ONCE) {
            store.write(|tx| Ok::<_, Error>(S::LibraryCoverChecks::keep_borrowed(tx, some)?))?;
        }
        Ok(())
    })
    .await
}

async fn check_and_compare<S: Services>(api: &Arc<Api<S>>, run: &Run) -> std::result::Result<(), Ended> {
    let checked = check_all(api, run).await;
    let compared = compare(api).await;
    let (connection, principal, view) = checked?;
    compared?;
    whole_covers::queue(api, &connection, &principal, view).await;
    Ok(())
}

pub(super) struct Source<K> {
    pub(super) library: K,
    pub(super) key: Arc<str>,
    pub(super) view: View,
    own: bool,
}

pub(super) async fn opened<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    principal: &str,
) -> std::result::Result<Source<S::KavitaClient>, Ended> {
    if connection != NATIVE {
        let (library, key, sections, age) = with_upstream(api, connection, principal)
            .await?
            .ok_or(Ended::Failed("reader_signed_out"))?;
        return Ok(Source {
            library,
            key: Arc::from(key.as_str()),
            view: view_of(connection, principal, &sections, age),
            own: false,
        });
    }
    let (state, p) = (Arc::clone(api), principal.to_owned());
    let (snapshot, sections) = api
        .db(move |store| {
            store.write(|tx| -> Result<_> {
                let sections = native::sections::<S>(tx, &p)?;
                let snapshot = native::provider::<S>(tx, &state, &p, &sections)?;
                Ok((
                    snapshot,
                    sections.into_iter().map(|section| section.id).collect::<Vec<_>>(),
                ))
            })
        })
        .await
        .map_err(|_| Ended::Failed("reader_signed_out"))?;
    Ok(Source {
        library: S::KavitaClient::local(snapshot),
        key: Arc::from(""),
        view: view_of(NATIVE, principal, &sections, None),
        own: true,
    })
}

enum Found {
    Seen(Due, Seen),
    Missing(Due),
    Unreachable,
    Broken(HelperError),
}

struct Round {
    seen: Vec<(Due, Seen)>,
    without: Vec<Due>,
    done: usize,
    total: usize,
}

fn kept<S: Services>(tx: &rusqlite::Transaction<'_>, run: &Run, round: &Round) -> Result<bool> {
    for (book, cover) in &round.seen {
        S::LibraryCoverChecks::keep(tx, book, Some(cover), now())?;
    }
    for book in &round.without {
        S::LibraryCoverChecks::keep(tx, book, None, now())?;
    }
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let total = Some(count(round.total));
    Ok(S::Jobs::report(tx, run, count(round.done), total, None)?)
}

async fn check_all<S: Services>(api: &Arc<Api<S>>, run: &Run) -> std::result::Result<(String, String, View), Ended> {
    let (connection, principal) = run.subject.rsplit_once('/').ok_or(Ended::Failed("unexpected_error"))?;
    let source = opened(api, connection, principal).await?;
    let view = source.view.clone();
    let (total, seen_before) = api
        .db(move |store| {
            store.read(|db| {
                Ok((
                    S::LibraryCoverChecks::due_count(db, &view, now())?,
                    S::LibraryCoverChecks::ever_seen(db, &view)?,
                ))
            })
        })
        .await?;
    let (mut done, mut unreachable, mut last) = (0, 0, None);
    let (mut answers, mut missing) = (source.own || seen_before, Vec::new());
    loop {
        let (view, after) = (source.view.clone(), last.clone());
        let due = api
            .db(move |store| {
                store.read(|db| {
                    Ok(S::LibraryCoverChecks::due(
                        db,
                        &view,
                        after.as_deref(),
                        PER_ROUND,
                        now(),
                    )?)
                })
            })
            .await?;
        let Some(end) = due.last() else { break };
        last = Some(end.copy.clone());
        done += due.len();
        let mut seen = Vec::new();
        for found in look_at(api, &source, due).await {
            match found {
                Found::Seen(book, cover) => seen.push((book, cover)),
                Found::Missing(book) => missing.push(book),
                Found::Unreachable => unreachable += 1,
                Found::Broken(error) => {
                    let program = api.prepare.helper.as_ref().map(Helper::program);
                    tracing::warn!(?program, %error, "The covers can't be checked until this is put right");
                    return Err(Ended::Failed("unexpected_error"));
                }
            }
        }
        if !(seen.is_empty() && missing.is_empty()) {
            unreachable = 0;
        }
        answers |= !seen.is_empty();
        let without = if answers {
            std::mem::take(&mut missing)
        } else {
            Vec::new()
        };
        let round = Round {
            seen,
            without,
            done,
            total: total.max(done),
        };
        let run = run.clone();
        if !api
            .db(move |store| store.write(|tx| kept::<S>(tx, &run, &round)))
            .await?
        {
            return Err(Ended::Superseded);
        }
        if unreachable > MOST_UNREACHABLE {
            return Err(Ended::Failed("library_unreachable"));
        }
    }
    Ok((connection.to_owned(), principal.to_owned(), source.view))
}

async fn look_at<S: Services>(api: &Arc<Api<S>>, source: &Source<S::KavitaClient>, due: Vec<Due>) -> Vec<Found> {
    let gate = Arc::new(tokio::sync::Semaphore::new(AT_ONCE));
    let mut looking = tokio::task::JoinSet::new();
    for book in due {
        let (api, gate) = (Arc::clone(api), Arc::clone(&gate));
        let (library, key) = (source.library.clone(), Arc::clone(&source.key));
        looking.spawn(async move {
            let _permit = gate.acquire_owned().await;
            let chapter = (book.chapter != WHOLE_SERIES).then_some(book.chapter.as_str());
            match library.cover(&key, &book.series, chapter).await {
                Ok(cover) => match seen(&api, cover).await {
                    Ok(seen) => Found::Seen(book, seen),
                    Err(error) => Found::Broken(error),
                },
                Err(Failure("upstream_not_found")) => Found::Missing(book),
                Err(_) => Found::Unreachable,
            }
        });
    }
    let mut found = Vec::new();
    while let Some(looked) = looking.join_next().await {
        found.push(looked.unwrap_or_else(|stopped| Found::Broken(HelperError::Io(stopped.into()))));
    }
    found
}

async fn seen<S: Services>(api: &Arc<Api<S>>, cover: Cover) -> std::result::Result<Seen, HelperError> {
    let api = Arc::clone(api);
    tokio::task::spawn_blocking(move || checked(&api, &cover.bytes))
        .await
        .unwrap_or_else(|stopped| Err(HelperError::Io(stopped.into())))
}

fn checked<S: Services>(api: &Api<S>, bytes: &[u8]) -> std::result::Result<Seen, HelperError> {
    let Some(helper) = &api.prepare.helper else {
        return Err(HelperError::Start(std::io::ErrorKind::NotFound.into()));
    };
    let file = temp(&api.prepare.dirs.covers(), "cover-", ".part")?;
    let read = std::fs::write(&file, bytes)
        .map_err(HelperError::from)
        .and_then(|()| check_file(helper, file.clone()));
    drop(std::fs::remove_file(&file));
    let checked = match read {
        Ok(checked) => checked,
        Err(HelperError::Crashed { .. } | HelperError::TimedOut(_) | HelperError::OutputTooLarge(_)) => None,
        Err(error @ (HelperError::Start(_) | HelperError::Unreadable(_) | HelperError::Io(_))) => return Err(error),
    };
    Ok(Seen {
        digest: Sha256::digest(bytes).to_vec(),
        checked,
    })
}

pub(super) fn served<S: Services>(api: &Arc<Api<S>>, copy: String, cover: Cover) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let changed = api
            .db(move |store| {
                let digest = Sha256::digest(&cover.bytes);
                let changed = store
                    .read(|db| Ok::<_, Error>(S::LibraryCoverChecks::replaced_file(db, &copy, digest.as_slice())?))?;
                Ok(changed.map(|book| (book, cover)))
            })
            .await;
        let Ok(Some((book, cover))) = changed else { return };
        let seen = match seen(&api, cover).await {
            Ok(seen) => seen,
            Err(error) => {
                tracing::warn!(%error, "A replaced cover could not be checked");
                return;
            }
        };
        let kept = api
            .db(move |store| {
                store.write(|tx| {
                    S::LibraryCoverChecks::keep(tx, &book, Some(&seen), now())?;
                    Ok(())
                })
            })
            .await;
        let kept = match kept {
            Ok(()) => compare(&api).await,
            Err(error) => Err(error),
        };
        if let Err(error) = kept {
            tracing::warn!(%error, "A replaced cover's check could not be kept");
        }
    });
}
