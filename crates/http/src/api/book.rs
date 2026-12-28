mod pick;
mod unlinked;

use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::{LivePlace, States as _};
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::loans::Loans as _;
use wordperch_library_api::offline::Offline as _;
use wordperch_library_api::own_covers::Seen;
use wordperch_reading_api::position::Position as _;

use rusqlite::Connection;
use wordperch_core::reading::kavita::ProgressLocator;
use wordperch_folders_api::NATIVE;
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::catalog::Series;
use wordperch_library_api::loans::Loan;
use wordperch_library_api::offline;
use wordperch_store::{Error, now};

use super::Api;
use super::account::Stop;
use super::audiobooks::covers;
use super::catalog::{Opening, Reader, Upstream, current, library_failed, with_upstream_and};
use super::own_cover::{self, Chosen};
use super::prepare::access::{lent_copy, lost};
use crate::Services;
pub(super) use pick::Pick;

pub(super) const WHOLE_SERIES: &str = "0";

const REMEMBER_SECONDS: i64 = 600;
const LIVE_PLACE_WAIT: Duration = Duration::from_secs(4);

pub(super) struct Opened {
    pub(super) connection: String,
    pub(super) title: String,
    pub(super) live: Option<ProgressLocator>,
}

pub(super) fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

pub(super) fn hidden() -> Stop {
    refused("book_not_found")
}

pub(super) async fn checked_edition<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    edition: &str,
    live: bool,
) -> Result<Opened, Stop> {
    let e = edition.to_owned();
    let book = api
        .db(move |store| store.read(|db| S::ReadingPosition::book_of(db, &e)))
        .await?
        .ok_or_else(|| refused("book_not_found"))?;
    match readable_book(api, reader, &book, live, edition).await {
        Err(Stop::Library(code)) if offline::DOWN.contains(&code) => {
            let title = offline_title(api, reader, &book).await?;
            Ok(Opened {
                title: title.ok_or(Stop::Library(code))?,
                live: None,
                connection: reader.connection.clone(),
            })
        }
        other => other,
    }
}

pub(super) async fn in_edition<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    block: impl FnOnce(&Connection, &str, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let reader = reader.clone();
    Ok(api
        .db(move |store| {
            let now = now();
            if !reader.scheduled {
                let grant = &reader.grant;
                return S::AccountsReader::account(store, grant, true, now, |db| block(db, &grant.id, now));
            }
            store.write(|tx| {
                super::prepare::require_current::<S>(tx, &reader)?;
                block(tx, &reader.grant.id, now)
            })
        })
        .await?)
}

pub(super) async fn with_book<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Result<(), Stop> {
    any_copy(api, reader, book).await.map(|_| ())
}

pub(in crate::api) async fn with_book_titled<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> Result<String, Stop> {
    any_copy(api, reader, book).await.map(|own| own.title)
}

pub(super) async fn any_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> Result<Own<S::KavitaClient>, Stop> {
    let (own, loan) = book_copy(api, reader, book).await?;
    closed(api, reader, loan.as_ref(), Ok(own)).await
}

pub(super) type Lent = Option<(Loan, Reader)>;

pub(super) async fn book_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> Result<(Own<S::KavitaClient>, Lent), Stop> {
    selected_copy(api, reader, book, None).await
}

pub(super) async fn open_loan<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> wordperch_store::Result<Option<Loan>> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    api.db(move |store| {
        let now = now();
        if store.read(|db| S::LibraryLoans::overdue(db, now))? {
            store.write(|tx| S::LibraryLoans::open(tx, &p, &b, now))
        } else {
            store.read(|db| S::LibraryLoans::open(db, &p, &b, now))
        }
    })
    .await
}

async fn selected_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    edition: Option<&str>,
) -> Result<(Own<S::KavitaClient>, Lent), Stop> {
    match open_loan(api, reader, book).await? {
        None => {
            let pick = edition.map_or(Pick::First, Pick::Edition);
            Ok((permitted_copy(api, reader, book, false, pick).await?.0, None))
        }
        Some(loan) => {
            let (own, _, lender) = lent_copy(api, reader, &loan).await?;
            Ok((own, Some((loan, lender))))
        }
    }
}

pub(super) async fn closed<S: Services, T>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    loan: Option<&(Loan, Reader)>,
    result: Result<T, Stop>,
) -> Result<T, Stop> {
    let value = match loan {
        None => result?,
        Some((loan, lender)) => {
            let lent = match result {
                Ok(value) => current(api, lender).await.map(|()| value),
                Err(stop) => Err(stop),
            };
            match lent {
                Ok(value) => value,
                Err(stop) => return Err(lost(api, loan, stop).await),
            }
        }
    };
    current(api, reader).await?;
    Ok(value)
}

pub(super) async fn opens_own<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Result<bool, Stop> {
    let opened = match own_copy(api, reader, book, false).await {
        Ok(_) => current(api, reader).await,
        Err(stop) => Err(stop),
    };
    match opened {
        Ok(()) => Ok(true),
        Err(Stop::Fail(Error::Failure("book_not_found"))) => Ok(false),
        Err(other) => Err(other),
    }
}

async fn readable_book<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    live: bool,
    edition: &str,
) -> Result<Opened, Stop> {
    let opened = read_book(api, reader, book, live, edition).await;
    if let Err(Stop::Fail(Error::Failure(code))) = &opened
        && offline::REFUSALS.contains(code)
    {
        forget(api, &reader.grant.id, book).await?;
    }
    opened
}

async fn read_book<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    live: bool,
    edition: &str,
) -> Result<Opened, Stop> {
    let (Own { upstream, title, .. }, loan) = selected_copy(api, reader, book, Some(edition)).await?;
    let action = async {
        if !upstream.can_download {
            return Err(refused("download_denied"));
        }
        remember(api, &reader.grant.id, book, &title).await?;
        Ok(if live && loan.is_none() {
            live_place(api, &upstream, &reader.grant.id, book).await
        } else {
            None
        })
    };
    let live = closed(api, reader, loan.as_ref(), action.await).await?;
    Ok(Opened {
        title,
        live,
        connection: upstream.source.connection,
    })
}

pub(super) struct Own<K> {
    pub(super) copy: String,
    pub(super) upstream: Upstream<K>,
    pub(super) series: Series,
    pub(super) chapter: String,
    pub(super) title: String,
    pub(super) beside: Vec<Reader>,
}

impl<K> Own<K> {
    pub(super) fn opened(self) -> Opening<K> {
        Opening {
            upstream: self.upstream,
            sources: self.beside,
        }
    }

    pub(super) fn label(&self) -> String {
        let section =
            wordperch_library_api::catalog::query::section(&self.upstream.source.connection, &self.series.library_id);
        self.upstream
            .libraries
            .iter()
            .find(|(id, _)| *id == section)
            .map_or_else(String::new, |(_, name)| name.clone())
    }
}

pub(super) type Order = Option<Result<Vec<String>, Failure>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Which {
    Shown,
    Found,
}

pub(super) async fn book_cover<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    which: Which,
) -> Result<wordperch_kavita_api::cover::Cover, Stop> {
    let (
        Own {
            copy,
            upstream,
            series,
            chapter,
            ..
        },
        loan,
    ) = book_copy(api, reader, book).await?;
    let (principal, wanted, asked) = (reader.grant.id.clone(), copy.clone(), book.to_owned());
    let own = api
        .db(move |store| {
            store.read(|db| {
                let seen = Seen {
                    principal: &principal,
                    book: &asked,
                    copy: &wanted,
                };
                own_cover::chosen::<S>(db, seen)
            })
        })
        .await?;
    if let Some(own) = own.filter(|_| which == Which::Shown) {
        current(api, &upstream.source).await?;
        let cover = match own {
            Chosen::Picture(cover) => Ok(cover),
            Chosen::Drawn => Err(hidden()),
        };
        return closed(api, reader, loan.as_ref(), cover).await;
    }
    let chapter = (chapter != WHOLE_SERIES).then_some(chapter.as_str());
    let recorded = match chapter {
        Some(chapter) if upstream.source.connection == NATIVE => covers::of_copy(api, chapter).await,
        _ => None,
    };
    let found = match recorded {
        Some(found) => found,
        None => match upstream.kavita.cover(&upstream.key, &series.id, chapter).await {
            Ok(cover) => {
                super::cover_checks::served(api, copy, cover.clone());
                Ok(super::prepare::covers::whole_cover(api, book, cover).await)
            }
            Err(failure) => Err(failure),
        },
    };
    let cover = match found {
        Ok(cover) => Ok(cover),
        Err(Failure("upstream_not_found")) => Err(hidden()),
        Err(Failure(code)) => {
            let account = &upstream.source;
            Err(library_failed(api, account, code).await)
        }
    };
    current(api, &upstream.source).await?;
    closed(api, reader, loan.as_ref(), cover).await
}

pub(super) async fn own_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    order: bool,
) -> Result<(Own<S::KavitaClient>, Order), Stop> {
    permitted_copy(api, reader, book, order, Pick::First).await
}

pub(super) async fn permitted_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    order: bool,
    pick: Pick<'_>,
) -> Result<(Own<S::KavitaClient>, Order), Stop> {
    let edition = pick.edition();
    let sources = super::catalog::available(api, reader).await?;
    let (id, principal) = (book.to_owned(), reader.grant.id.clone());
    let stays = matches!(pick, Pick::Reading);
    let (candidates, read) = api
        .db(move |store| {
            store.read(|db| {
                let read = if stays {
                    S::LibraryCopies::last_read(db, &principal, &id)?
                } else {
                    Vec::new()
                };
                Ok((
                    S::LibraryCopies::candidates(db, &id, &principal, edition.as_deref())?,
                    read,
                ))
            })
        })
        .await?;
    let mut failure = None;
    let mut passed_over = Vec::new();
    let mut silent = false;
    for copy in candidates {
        if !pick.allows(&copy.id) {
            continue;
        }
        let own_reading = read.contains(&copy.id);
        if silent && !own_reading {
            break;
        }
        let Some(source) = sources.iter().find(|r| r.connection == copy.connection) else {
            passed_over.push(copy);
            continue;
        };
        match from_source(api, source, copy, order).await {
            Ok((own, files)) => return Ok((Own { beside: sources, ..own }, files)),
            Err(Stop::Fail(Error::Failure("book_not_found"))) => {}
            Err(stop @ Stop::Library(_)) => {
                silent |= own_reading;
                failure = Some(stop);
            }
            Err(other) => return Err(other),
        }
    }
    match failure {
        Some(stop) => Err(stop),
        None => Err(unlinked::why_not_here(api, reader, passed_over).await),
    }
}

async fn from_source<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    copy: wordperch_library_api::copies::Copy,
    order: bool,
) -> Result<(Own<S::KavitaClient>, Order), Stop> {
    let (work, id) = (copy.work.clone(), copy.id.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogQuery::book_by_copy(db, &work, &id)?)))
        .await?;
    let series = copy.series.clone();
    let reached = with_upstream_and(
        api,
        reader,
        Some((&copy.series, &copy.chapter)),
        |kavita, key| async move {
            if order {
                let (detail, files) = tokio::join!(kavita.series(&key, &series), kavita.reading_order(&key, &series));
                (detail, Some(files))
            } else {
                (kavita.series(&key, &series).await, None)
            }
        },
    )
    .await;
    let (upstream, (detail, files)) = match reached {
        Err(Stop::Library("upstream_not_found")) => return Err(hidden()),
        other => other?,
    };
    let detail = match detail {
        Ok(series) => series,
        Err(Failure("upstream_access_denied" | "upstream_not_found")) => return Err(hidden()),
        Err(Failure(code)) => return Err(library_failed(api, reader, code).await),
    };
    let section = wordperch_library_api::catalog::query::section(&reader.connection, &detail.library_id);
    if !upstream.libraries.iter().any(|(id, _)| *id == section) {
        return Err(hidden());
    }
    if listed
        .as_ref()
        .is_some_and(|l| !S::LibraryCatalogQuery::view_permits(&upstream.view(), l))
    {
        return Err(hidden());
    }
    current(api, reader).await?;
    let title = listed.map_or_else(|| detail.name.clone(), |l| l.title);
    Ok((
        Own {
            copy: copy.id,
            upstream,
            series: detail,
            chapter: copy.chapter,
            title,
            beside: Vec::new(),
        },
        files,
    ))
}

async fn live_place<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
    principal: &str,
    book: &str,
) -> Option<ProgressLocator> {
    let asked = async {
        let chapter = library_chapter(api, upstream, book).await?;
        let place = upstream.kavita.reader_progress(&upstream.key, &chapter).await?;
        Some((chapter, place))
    };
    let (chapter, place) = tokio::time::timeout(LIVE_PLACE_WAIT, asked).await.ok().flatten()?;
    let known = (principal, upstream.source.connection.as_str());
    keep_place(api, known, book, &chapter, &place).await;
    Some(place)
}

pub(super) async fn library_chapter<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
    book: &str,
) -> Option<String> {
    let (c, b) = (upstream.source.connection.clone(), book.to_owned());
    let (series, chapter) = api
        .db(move |store| {
            store.read(|db| {
                let copy = S::LibraryCopies::of(db, &c, &b)?.map(|copy| (copy.series, copy.chapter));
                if let Some(known) = copy.as_ref().filter(|(_, chapter)| chapter != WHOLE_SERIES) {
                    return Ok(Some(known.clone()));
                }
                if let Some(only) = S::LibraryCatalogStates::only_chapter(db, &c, &b)? {
                    return Ok(Some((String::new(), only)));
                }
                let listed = S::LibraryCatalogQuery::book(db, &c, &b)?;
                Ok(listed
                    .map(|book| (book.upstream_series, book.upstream_chapter))
                    .or(copy))
            })
        })
        .await
        .ok()
        .flatten()?;
    if chapter != WHOLE_SERIES {
        return Some(chapter);
    }
    let order = upstream.kavita.reading_order(&upstream.key, &series).await.ok()?;
    let only = order.into_iter().next()?;
    let (c, b, found) = (upstream.source.connection.clone(), book.to_owned(), only.clone());
    let kept = api
        .db(move |store| store.write(|tx| Ok(S::LibraryCatalogStates::keep_only_chapter(tx, &c, &b, &found)?)))
        .await;
    if let Err(why) = kept {
        tracing::warn!(%why, "A book's ID in the library could not be kept");
    }
    Some(only)
}

pub(super) async fn keep_place<S: Services>(
    api: &Arc<Api<S>>,
    (principal, connection): (&str, &str),
    book: &str,
    chapter: &str,
    place: &ProgressLocator,
) {
    let (principal, connection) = (principal.to_owned(), connection.to_owned());
    let (book, chapter, place) = (book.to_owned(), chapter.to_owned(), place.clone());
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                let live = LivePlace {
                    connection: &connection,
                    place: &place,
                };
                Ok(S::LibraryCatalogStates::keep_library_place(
                    tx, &principal, &book, &chapter, live,
                )?)
            })
        })
        .await;
    if let Err(why) = kept {
        tracing::warn!(%why, "A place in the library could not be kept");
    }
}

pub(super) async fn remember<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    work: &str,
    title: &str,
) -> Result<(), Stop> {
    let now = now();
    let key = format!("{principal}\n{work}");
    let last = api
        .access_written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .copied();
    if last.is_some_and(|at| now - at < REMEMBER_SECONDS) {
        return Ok(());
    }
    let (p, w, t) = (principal.to_owned(), work.to_owned(), title.to_owned());
    api.db(move |store| store.write(|tx| Ok(S::LibraryOffline::confirm(tx, &p, &w, &t, now)?)))
        .await?;
    api.access_written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, now);
    Ok(())
}

pub(super) async fn forget<S: Services>(api: &Arc<Api<S>>, principal: &str, work: &str) -> Result<(), Stop> {
    api.access_written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&format!("{principal}\n{work}"));
    let (p, w) = (principal.to_owned(), work.to_owned());
    Ok(api
        .db(move |store| store.write(|tx| Ok(S::LibraryOffline::revoke(tx, &p, &w)?)))
        .await?)
}

async fn offline_title<S: Services>(api: &Arc<Api<S>>, reader: &Reader, work: &str) -> Result<Option<String>, Stop> {
    let (grant, c, w) = (reader.grant.clone(), reader.connection.clone(), work.to_owned());
    Ok(api
        .db(move |store| {
            let now = now();
            store.read(|db| S::AccountsReader::require_current(db, &grant, &c, now))?;
            store.write(|tx| S::LibraryLoans::expire(tx, now))?;
            store.read(|db| Ok(S::LibraryOffline::title(db, &grant.id, &w, now)?))
        })
        .await?)
}
