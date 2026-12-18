//! A reader's access to one book, the check every per-book route makes first (Kotlin `Library.withCheckedEdition`,
//! `withReadableBook`, `withBook`, `ownBook` and `ownCopy`, the "KB pipeline").
//!
//! For an edition: the edition's book, then the reader's loans (past-due ones end), the book's copy in the active
//! library and its catalogue row, then Kavita: the reader's account and libraries together with the copy's series
//! ([`with_upstream_and`]). The reader may read the book when the series' library is one they may see, the catalogue
//! allows the book's age rating, and they may download. That confirms their offline access to it ([`remember`]);
//! the library refusing the book takes it away ([`forget`]). When Kavita doesn't answer at all, a book confirmed in
//! the last 30 days stays readable ([`offline_title`]). The route's own work then runs in one transaction once the
//! reader is still signed in the same way ([`in_edition`]).
//!
//! Without an edition, [`with_book`] is Kotlin's plain `withBook`: the reader may open the book through the active
//! library, with no download check, no offline confirmation and no reading on while Kavita is down. [`book_cover`] is
//! the same check with the cover as its action, asked of Kavita before the closing `stillCurrent`.
//!
//! A book another reader lent this one goes to Kotlin before anything is written for it: its access is the lender's
//! (`withLoan`). Talk and plugins' views and suggestions, which write nothing for the book, open a borrowed one here
//! ([`any_copy`]). [`opens_own`] is `opensOwn`, which lending asks of both readers. Kotlin's `ownBook` also tries
//! the copies in other libraries (#187), but its build opens none (`LibraryWiring.shared` is `NONE`), so only the
//! active library's copy is read here.

use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, now, reader as accounts};
use wordperch_domain::reading::kavita::ProgressLocator;
use wordperch_kavita::{Failure, Series};
use wordperch_library::catalog::query;
use wordperch_library::{copies, loans, offline};

use super::Api;
use super::account::Stop;
use super::catalog::{Reader, Upstream, current, library_failed, with_upstream_and};

/// The chapter key of a series' only book (`WHOLE_SERIES`): such a book stands for its whole series.
pub(super) const WHOLE_SERIES: &str = "0";

/// How long a confirmation of offline access holds before the next one is written (`rememberAccess`).
const REMEMBER_SECONDS: i64 = 600;

/// How much of the reader's access a route needs.
#[derive(Clone, Copy)]
enum Access {
    /// `withBook`: the reader may open the book through the library.
    Open,
    /// `withReadableBook`: they may also download it, which confirms their offline access; with `live`, Kavita's own
    /// reader's place is read too.
    Read { live: bool },
}

/// What a route may use once the reader may read the edition's book.
pub(super) struct Opened {
    /// The book's title: its own in the catalogue, else its Kavita series' name, or the one kept for offline reading.
    pub(super) title: String,
    /// Kavita's own reader's place in the book, read in the same check, when asked for and Kavita has one.
    pub(super) live: Option<ProgressLocator>,
}

pub(super) fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// `CopyHidden` with no other copy to try: this reader can't open the book through the active library.
pub(super) fn hidden() -> Stop {
    refused("book_not_found")
}

/// Kotlin's `withCheckedEdition` up to its action: whether the reader of `reader` may read `edition`'s book now, or
/// may still while Kavita is down. With `live`, Kavita's own reader's place in the book is read in the same check.
pub(super) async fn checked_edition(
    api: &Arc<Api>,
    reader: &Reader,
    edition: &str,
    live: bool,
) -> Result<Opened, Stop> {
    let (e, p) = (edition.to_owned(), reader.grant.id.clone());
    let (book, elsewhere) = api
        .db(move |store| {
            store.read(|db| {
                let Some(book) = wordperch_reading::position::book_of(db, &e)? else {
                    return Ok((None, false));
                };
                let elsewhere = lent(db, &p, &book)?;
                Ok((Some(book), elsewhere))
            })
        })
        .await?;
    let book = book.ok_or_else(|| refused("book_not_found"))?;
    if elsewhere {
        return Err(Stop::Forward);
    }
    match readable_book(api, reader, &book, live).await {
        Err(Stop::Library(code)) if offline::DOWN.contains(&code) => {
            let title = offline_title(api, reader, &book).await?;
            Ok(Opened {
                title: title.ok_or(Stop::Library(code))?,
                live: None,
            })
        }
        other => other,
    }
}

/// Whether the reader holds a loan of this book, which Kotlin reads through the lender's access.
pub(super) fn lent(db: &Connection, principal: &str, book: &str) -> wordperch_accounts::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM book_loan WHERE borrower_id=? AND book_id=? AND ended_at IS NULL",
            [principal, book],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Kotlin's `withEdition` action: `block` on one transaction, once the reader is still signed in the same way.
pub(super) async fn in_edition<T: Send + 'static>(
    api: &Arc<Api>,
    reader: &Reader,
    block: impl FnOnce(&Connection, &str, i64) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let reader = reader.clone();
    Ok(api
        .db(move |store| {
            let now = now();
            if !reader.scheduled {
                let grant = &reader.grant;
                return accounts::account(store, grant, true, now, |db| block(db, &grant.id, now));
            }
            // A reader found without a session (a reading app's): still active, with the same key, in this library.
            store.write(|tx| {
                if !super::prepare::still(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(tx, &reader.grant.id, now)
            })
        })
        .await?)
}

/// Kotlin's `withBook` with no action, for a reader who holds no loan of `book`: a borrowed book's access is the
/// lender's, and goes to Kotlin before anything is written for it.
pub(super) async fn with_book(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<(), Stop> {
    with_book_titled(api, reader, book).await.map(|_| ())
}

/// [`with_book`], with the book's title as its action reads it (`row.name`).
pub(super) async fn with_book_titled(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<String, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    open_loan(api, reader, book).await?;
    own_book(api, reader, book, Access::Open)
        .await
        .map(|opened| opened.title)
}

/// Kotlin's `withBook` up to its action, for a reader who holds no loan of `book`: the action then asks Kavita what
/// it needs with the reader's account, and the caller closes with [`current`]. A borrowed book goes to Kotlin.
pub(super) async fn own_open(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<Own, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    open_loan(api, reader, book).await?;
    own_copy(api, reader, book, false).await.map(|(own, _)| own)
}

/// `withBook(grant, book) { _, row, _, _ -> row.name }` for a reader who holds no loan of `book`: the series' name
/// as Kavita gives it (`aiThreadBook`).
pub(super) async fn series_name(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<String, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    open_loan(api, reader, book).await?;
    let (own, _) = own_copy(api, reader, book, false).await?;
    current(api, reader).await?;
    Ok(own.series.name)
}

/// `withBook(grant, book) { _, series, _, _ -> series.name }` for Talk (`voicePassage`), a borrowed book included
/// ([`any_copy`]).
pub(super) async fn talk_series_name(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<String, Stop> {
    any_copy(api, reader, book).await.map(|own| own.series.name)
}

/// `withBook(grant, book) { _, row, _, _ -> row.name }`, a borrowed book included ([`any_copy`]): the book's title for
/// plugins' views and metadata suggestions (`detail`, `displayBookTitle`), which write nothing for the book.
pub(in crate::api) async fn any_title(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<String, Stop> {
    any_copy(api, reader, book).await.map(|own| own.title)
}

/// Kotlin's `withBook` up to its action for a route that writes nothing for the book: a book another reader lent this
/// one opens through the lender's access (prepare's `withLoan`, `lent_copy`), any other through the reader's own.
async fn any_copy(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<Own, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    let loan = api
        .db(move |store| store.write(|tx| loans::open(tx, &p, &b, now())))
        .await?;
    let Some(loan) = loan else {
        let (own, _) = own_copy(api, reader, book, false).await?;
        current(api, reader).await?;
        return Ok(own);
    };
    let (own, _, lender) = super::prepare::access::lent_copy(api, reader, &loan).await?;
    // `ownCopy`'s closing check for the lender, inside `withLoan`'s catch, then the borrower's.
    if let Err(stop) = current(api, &lender).await {
        return Err(super::prepare::access::lost(api, &loan, stop).await);
    }
    current(api, reader).await?;
    Ok(own)
}

/// `opensOwn`: whether the reader opens `book` through their own access, not a loan (`ownBook`, with no loans
/// read). Only `book_not_found` is a no; any other refusal stands.
pub(super) async fn opens_own(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<bool, Stop> {
    match own_book(api, reader, book, Access::Open).await {
        Ok(_) => Ok(true),
        Err(Stop::Fail(Error::Failure("book_not_found"))) => Ok(false),
        Err(other) => Err(other),
    }
}

/// `Loans.open` in `withBook`: past-due loans end first, any reader's. A loan made since the caller looked is the
/// lender's access, in Kotlin.
async fn open_loan(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<(), Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    let loan = api
        .db(move |store| store.write(|tx| loans::open(tx, &p, &b, now())))
        .await?;
    if loan.is_some() { Err(Stop::Forward) } else { Ok(()) }
}

/// `withReadableBook`: [`own_book`], then the reader's offline access to the book follows the library's answer.
async fn readable_book(api: &Arc<Api>, reader: &Reader, book: &str, live: bool) -> Result<Opened, Stop> {
    let opened = match open_loan(api, reader, book).await {
        Ok(()) => own_book(api, reader, book, Access::Read { live }).await,
        Err(stop) => Err(stop),
    };
    if let Err(Stop::Fail(Error::Failure(code))) = &opened
        && offline::REFUSALS.contains(code)
    {
        forget(api, &reader.grant.id, book).await?;
    }
    opened
}

/// `ownBook` for the active library's copy, then `ownCopy`'s checks, the action `access` asks for and `ownCopy`'s
/// closing `stillCurrent`.
async fn own_book(api: &Arc<Api>, reader: &Reader, book: &str, access: Access) -> Result<Opened, Stop> {
    let (Own { upstream, title, .. }, _) = own_copy(api, reader, book, false).await?;
    let live = match access {
        Access::Open => None,
        Access::Read { live } => {
            if !upstream.can_download {
                return Err(refused("download_denied"));
            }
            remember(api, &reader.grant.id, book, &title).await?;
            if live {
                live_place(api, &upstream, &reader.connection, book).await
            } else {
                None
            }
        }
    };
    current(api, reader).await?;
    Ok(Opened { title, live })
}

/// What `ownCopy` hands its action: the reader's Kavita account, the copy's series and the book's chapter in it
/// (`WHOLE_SERIES` for the series' only book), and the book's title.
pub(super) struct Own {
    pub(super) upstream: Upstream,
    pub(super) series: Series,
    pub(super) chapter: String,
    pub(super) title: String,
}

impl Own {
    /// The name of the library the copy's series is in, as the reader's account lists it (`withBook`'s `label`).
    pub(super) fn label(&self) -> String {
        let section = query::qualify(&self.series.library_id);
        self.upstream
            .libraries
            .iter()
            .find(|(id, _)| *id == section)
            .map_or_else(String::new, |(_, name)| name.clone())
    }
}

/// A series' books in reading order, asked for alongside the reader's account when the caller will need them.
pub(super) type Order = Option<Result<Vec<String>, Failure>>;

/// Kotlin's `withBook` with the cover as its action (`cover`, `displayCover`): the book's own cover when it is one of
/// several in its series, else the series' cover, asked once the reader may open the book. Kavita refusing the
/// reader's key signs them out; a cover Kavita doesn't have hides the book, as `ownCopy` takes `upstream_not_found`.
pub(super) async fn book_cover(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<wordperch_kavita::Cover, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    open_loan(api, reader, book).await?;
    let (
        Own {
            upstream,
            series,
            chapter,
            ..
        },
        _,
    ) = own_copy(api, reader, book, false).await?;
    let chapter = (chapter != WHOLE_SERIES).then_some(chapter.as_str());
    let cover = match upstream.kavita.cover(&upstream.key, &series.id, chapter).await {
        Ok(cover) => cover,
        Err(Failure("upstream_not_found")) => return Err(hidden()),
        Err(Failure(code)) => return Err(library_failed(api, reader, code).await),
    };
    current(api, reader).await?;
    Ok(cover)
}

/// `ownBook` for the active library's copy, then `ownCopy` up to its action: the reader may open the book there.
/// With `order`, the series' books in reading order are asked for in the same round trip.
pub(super) async fn own_copy(api: &Arc<Api>, reader: &Reader, book: &str, order: bool) -> Result<(Own, Order), Stop> {
    let (b, c) = (book.to_owned(), reader.connection.clone());
    let found = api
        .db(move |store| {
            store.read(|db| {
                let Some(copy) = copies::of(db, &c, &b)? else {
                    return Ok(None);
                };
                let listed = match query::book_by_copy(db, &b, &copy.id)? {
                    Some(listed) => Some(listed),
                    None => query::book(db, &c, &b)?,
                };
                Ok(Some((copy, listed)))
            })
        })
        .await?;
    let (copy, listed) = found.ok_or_else(hidden)?;
    let series = copy.series.clone();
    let reached = with_upstream_and(api, reader, |kavita, key| async move {
        if order {
            let (detail, files) = tokio::join!(kavita.series(&key, &series), kavita.reading_order(&key, &series));
            (detail, Some(files))
        } else {
            (kavita.series(&key, &series).await, None)
        }
    })
    .await;
    let (upstream, (detail, files)) = match reached {
        Err(Stop::Library("upstream_not_found")) => return Err(hidden()),
        other => other?,
    };
    let detail = series_of(detail)?;
    let section = query::qualify(&detail.library_id);
    if !upstream.libraries.iter().any(|(id, _)| *id == section) {
        return Err(hidden());
    }
    if listed
        .as_ref()
        .is_some_and(|l| !upstream.view(&reader.connection).allows(l))
    {
        return Err(hidden());
    }
    let title = listed.map_or_else(|| detail.name.clone(), |l| l.title);
    Ok((
        Own {
            upstream,
            series: detail,
            chapter: copy.chapter,
            title,
        },
        files,
    ))
}

/// The copy's series as Kavita answered: some of Kavita's per-item checks refuse a current key, so a refusal or a
/// series Kavita doesn't know hides the copy (`CopyHidden`); anything else is the library's failure.
fn series_of(detail: Result<Series, Failure>) -> Result<Series, Stop> {
    match detail {
        Ok(series) => Ok(series),
        Err(Failure("upstream_key_rejected" | "upstream_access_denied" | "upstream_not_found")) => Err(hidden()),
        Err(Failure(code)) => Err(Stop::Library(code)),
    }
}

/// `kavitaLiveIn`: Kavita's own reader's place in `book`, by the copy's chapter or else the catalogue's; `None` when
/// the book is its series' only one, Kavita has none, or anything fails.
async fn live_place(api: &Arc<Api>, upstream: &Upstream, connection: &str, book: &str) -> Option<ProgressLocator> {
    let (c, b) = (connection.to_owned(), book.to_owned());
    let chapter = api
        .db(move |store| {
            store.read(|db| {
                let copy = copies::of(db, &c, &b)?.map(|copy| copy.chapter);
                if let Some(chapter) = copy.filter(|ch| ch != WHOLE_SERIES) {
                    return Ok(Some(chapter));
                }
                Ok(query::book(db, &c, &b)?
                    .map(|listed| listed.upstream_chapter)
                    .filter(|ch| ch != WHOLE_SERIES))
            })
        })
        .await
        .ok()
        .flatten()?;
    upstream.kavita.reader_progress(&upstream.key, &chapter).await
}

/// `rememberAccess`: the library confirmed the reader may read `work`; written at most every ten minutes per reader
/// and book by this process, as Kotlin's own memory does (S9: either server writing it is as good).
pub(super) async fn remember(api: &Arc<Api>, principal: &str, work: &str, title: &str) -> Result<(), Stop> {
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
    api.db(move |store| store.write(|tx| Ok(offline::confirm(tx, &p, &w, &t, now)?)))
        .await?;
    api.access_written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, now);
    Ok(())
}

/// `forgetAccess`: the library refused the reader `work`, so they may no longer read it offline.
pub(super) async fn forget(api: &Arc<Api>, principal: &str, work: &str) -> Result<(), Stop> {
    api.access_written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&format!("{principal}\n{work}"));
    let (p, w) = (principal.to_owned(), work.to_owned());
    Ok(api
        .db(move |store| store.write(|tx| Ok(offline::revoke(tx, &p, &w)?)))
        .await?)
}

/// `offlineTitle`: the book's title while Kavita is down, when the reader may still read it offline.
async fn offline_title(api: &Arc<Api>, reader: &Reader, work: &str) -> Result<Option<String>, Stop> {
    let (grant, c, w) = (reader.grant.clone(), reader.connection.clone(), work.to_owned());
    Ok(api
        .db(move |store| {
            let now = now();
            if !store.read(|db| accounts::still_current(db, &grant, &c, now))? {
                return Err(Error::Failure("sign_in_required"));
            }
            store.write(|tx| loans::expire(tx, now))?;
            store.read(|db| Ok(offline::title(db, &grant.id, &w, now)?))
        })
        .await?)
}
