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
//! library, with no download check, no offline confirmation and no reading on while Kavita is down.
//!
//! A book another reader lent this one goes to Kotlin before anything is written for it: its access is the lender's
//! (`withLoan`). Kotlin's `ownBook` also tries the copies in other libraries (#187), but its build opens none
//! (`LibraryWiring.shared` is `NONE`), so only the active library's copy is read here.

use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, now, reader as accounts};
use wordperch_domain::reading::kavita::ProgressLocator;
use wordperch_kavita::{Failure, Series};
use wordperch_library::catalog::query;
use wordperch_library::{copies, loans, offline};

use super::Api;
use super::account::Stop;
use super::catalog::{Reader, Upstream, current, with_upstream_and};

/// The chapter key of a series' only book (`WHOLE_SERIES`): such a book stands for its whole series.
const WHOLE_SERIES: &str = "0";

/// How long a confirmation of offline access holds before the next one is written (`rememberAccess`).
const REMEMBER_SECONDS: i64 = 600;

/// What a route may use once the reader may read the edition's book.
pub(super) struct Opened {
    /// The book's title: its own in the catalogue, else its Kavita series' name, or the one kept for offline reading.
    pub(super) title: String,
    /// Kavita's own reader's place in the book, read in the same check, when asked for and Kavita has one.
    pub(super) live: Option<ProgressLocator>,
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

/// `CopyHidden` with no other copy to try: this reader can't open the book through the active library.
fn hidden() -> Stop {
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
fn lent(db: &Connection, principal: &str, book: &str) -> wordperch_accounts::Result<bool> {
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
    let grant = reader.grant.clone();
    Ok(api
        .db(move |store| {
            let now = now();
            accounts::account(store, &grant, true, now, |db| block(db, &grant.id, now))
        })
        .await?)
}

/// What a check of the reader's access to a book is for.
#[derive(Clone, Copy)]
enum Access {
    /// `withReadableBook`: reading it, which needs downloads and confirms offline access; with `live`, Kavita's own
    /// reader's place is read too.
    Read { live: bool },
    /// `withBook`'s own check: opening it, as a TV or the phone's remote asks to.
    Open,
}

/// Kotlin's plain `withBook(grant, book) {}`: whether the reader may open `book` through the active library now.
pub(super) async fn with_book(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<(), Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    if api.db(move |store| store.read(|db| lent(db, &p, &b))).await? {
        return Err(Stop::Forward);
    }
    own_book(api, reader, book, Access::Open).await.map(|_| ())
}

/// `withReadableBook`: [`own_book`], then the reader's offline access to the book follows the library's answer.
async fn readable_book(api: &Arc<Api>, reader: &Reader, book: &str, live: bool) -> Result<Opened, Stop> {
    let opened = own_book(api, reader, book, Access::Read { live }).await;
    if let Err(Stop::Fail(Error::Failure(code))) = &opened
        && offline::REFUSALS.contains(code)
    {
        forget(api, &reader.grant.id, book).await?;
    }
    opened
}

/// `withBook` and `ownBook` for the active library's copy, then `ownCopy`'s checks, `withReadableBook`'s action when
/// reading, and `ownCopy`'s closing `stillCurrent`.
async fn own_book(api: &Arc<Api>, reader: &Reader, book: &str, access: Access) -> Result<Opened, Stop> {
    let (p, b, c) = (reader.grant.id.clone(), book.to_owned(), reader.connection.clone());
    let found = api
        .db(move |store| {
            // `Loans.open` ends past-due loans first.
            if store.write(|tx| loans::open(tx, &p, &b, now()))?.is_some() {
                return Ok(None);
            }
            store.read(|db| {
                let Some(copy) = copies::of(db, &c, &b)? else {
                    return Ok(Some(None));
                };
                let listed = match query::book_by_copy(db, &b, &copy.id)? {
                    Some(listed) => Some(listed),
                    None => query::book(db, &c, &b)?,
                };
                Ok(Some(Some((copy, listed))))
            })
        })
        .await?;
    // A loan made since the read before: the lender's access, in Kotlin.
    let (copy, listed) = found.ok_or(Stop::Forward)?.ok_or_else(hidden)?;
    let series = copy.series.clone();
    let reached = with_upstream_and(
        api,
        reader,
        |kavita, key| async move { kavita.series(&key, &series).await },
    )
    .await;
    let (upstream, detail) = match reached {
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
    let title = listed.map_or(detail.name, |l| l.title);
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
async fn remember(api: &Arc<Api>, principal: &str, work: &str, title: &str) -> Result<(), Stop> {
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
async fn forget(api: &Arc<Api>, principal: &str, work: &str) -> Result<(), Stop> {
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
