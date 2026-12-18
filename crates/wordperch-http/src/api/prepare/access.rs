//! `withReadableBook(order = true)` for preparing: the reader may read and download the book, through their own
//! account or, for a book another reader lent them, the lender's (`withLoan`, #100). Its action, fetching and
//! reading the file, runs between [`open`] (loans, the copy and its permissions) and [`close`] (the copy is still
//! current).

use std::sync::Arc;

use wordperch_accounts::{Error, now};
use wordperch_kavita::Failure;
use wordperch_library::loans::{self, Loan, Reason};
use wordperch_library::{catalog::query, offline};

use crate::api::Api;
use crate::api::account::Stop;
use crate::api::book::{Order, Own, forget, own_copy, refused, remember};
use crate::api::catalog::{Reader, Upstream, current, library_failed, scheduled, with_upstream};

/// The book as prepare's action reads it.
pub(in crate::api) struct Readable {
    /// The account the file is fetched with: the reader's, or the lender's for a loan.
    pub(in crate::api) upstream: Upstream,
    pub(in crate::api) series: String,
    /// The book's chapter in its series, `0` for a series' only book.
    pub(in crate::api) chapter: String,
    pub(in crate::api) title: String,
    /// Read through the reader's own account (`BookSource.own`): only then may an earlier fetch stand for the file.
    pub(in crate::api) own: bool,
    order: Order,
    loan: Option<(Loan, Reader)>,
}

impl Readable {
    /// The series' books in reading order: the answer asked for alongside the account, or a new request; a failure
    /// is the library's code.
    pub(in crate::api) async fn reading_order(&mut self) -> Result<Vec<String>, &'static str> {
        let answer = match self.order.take() {
            Some(answer) => answer,
            None => {
                self.upstream
                    .kavita
                    .reading_order(&self.upstream.key, &self.series)
                    .await
            }
        };
        answer.map_err(|Failure(code)| code)
    }

    /// Whose account a failure of the action belongs to: the lender's for a loan.
    pub(in crate::api) fn account<'a>(&'a self, reader: &'a Reader) -> &'a Reader {
        self.loan.as_ref().map_or(reader, |(_, lender)| lender)
    }
}

/// The library's failure in the action, as `withUpstream` and `ownCopy` take it: a book Kavita doesn't know hides
/// the copy, a rejected key unlinks the account that asked.
pub(in crate::api) async fn action_failed(
    api: &Arc<Api>,
    readable: &Readable,
    reader: &Reader,
    code: &'static str,
) -> Stop {
    if code == "upstream_not_found" {
        return refused("book_not_found");
    }
    library_failed(api, readable.account(reader), code).await
}

/// `withReadableBook` up to its action: loans first (past-due ones end), then the copy, the download permission and
/// the reader's offline access to the book.
pub(in crate::api) async fn open(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<Readable, Stop> {
    let opened = async {
        let (p, b) = (reader.grant.id.clone(), book.to_owned());
        let loan = api
            .db(move |store| store.write(|tx| loans::open(tx, &p, &b, now())))
            .await?;
        let readable = if let Some(loan) = loan {
            with_loan(api, reader, loan).await?
        } else {
            let (own, order) = own_copy(api, reader, book, true).await?;
            readable(own, order, true, None)
        };
        if !readable.upstream.can_download {
            return Err(refused("download_denied"));
        }
        remember(api, &reader.grant.id, book, &readable.title).await?;
        Ok(readable)
    }
    .await;
    match opened {
        Err(stop) => Err(refused_access(api, reader, book, None, stop).await),
        Ok(readable) => Ok(readable),
    }
}

fn readable(own: Own, order: Order, mine: bool, loan: Option<(Loan, Reader)>) -> Readable {
    Readable {
        upstream: own.upstream,
        series: own.series.id,
        chapter: own.chapter,
        title: own.title,
        own: mine,
        order,
        loan,
    }
}

/// `withLoan` up to its action: the borrower's age limit applies, then the lender's own access to the book.
async fn with_loan(api: &Arc<Api>, reader: &Reader, loan: Loan) -> Result<Readable, Stop> {
    let (own, order, lender) = lent_copy(api, reader, &loan).await?;
    Ok(readable(own, order, false, Some((loan, lender))))
}

/// `withLoan`'s checks and the lender's copy (`ownBook(lender)`), without `ownCopy`'s closing checks: the copy, its
/// reading order if any, and the lender the book opens through. A lender who can no longer open it ends the loan.
pub(in crate::api) async fn lent_copy(
    api: &Arc<Api>,
    reader: &Reader,
    loan: &Loan,
) -> Result<(Own, Order, Reader), Stop> {
    let age = with_upstream(api, reader).await?.age;
    let (b, c) = (loan.book.clone(), reader.connection.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(query::book(db, &c, &b)?)))
        .await?;
    if let Some(listed) = &listed {
        let view = query::View {
            connection: reader.connection.clone(),
            sections: query::parse(&listed.library_id)
                .map(str::to_owned)
                .into_iter()
                .collect(),
            age,
        };
        if !view.allows(listed) {
            return Err(refused("book_not_found"));
        }
    }
    let lender = match scheduled(api, &loan.lender).await {
        Ok(lender) => lender,
        Err(Stop::Fail(Error::Failure(_))) => {
            end_loan(api, loan).await?;
            return Err(refused("book_not_found"));
        }
        Err(other) => return Err(other),
    };
    match own_copy(api, &lender, &loan.book, false).await {
        Ok((own, order)) => Ok((own, order, lender)),
        Err(stop) => Err(lost(api, loan, stop).await),
    }
}

/// A lender who can no longer open or download the book ends the loan.
pub(in crate::api) async fn lost(api: &Arc<Api>, loan: &Loan, stop: Stop) -> Stop {
    if matches!(stop, Stop::Fail(Error::Failure("book_not_found" | "download_denied")))
        && let Err(other) = end_loan(api, loan).await
    {
        return other;
    }
    stop
}

async fn end_loan(api: &Arc<Api>, loan: &Loan) -> Result<(), Stop> {
    let loan = loan.clone();
    Ok(api
        .db(move |store| store.write(|tx| loans::end(tx, &loan, Reason::LenderLostAccess, now())))
        .await?)
}

/// The library refused the reader the book: they may no longer read it offline (`withReadableBook`'s catch).
async fn refused_access(api: &Arc<Api>, reader: &Reader, book: &str, loan: Option<&Loan>, stop: Stop) -> Stop {
    let stop = match loan {
        Some(loan) => lost(api, loan, stop).await,
        None => stop,
    };
    if let Stop::Fail(Error::Failure(code)) = &stop
        && offline::REFUSALS.contains(code)
        && let Err(other) = forget(api, &reader.grant.id, book).await
    {
        return other;
    }
    stop
}

/// After the action: `ownCopy`'s closing `stillCurrent` (the lender's, then the borrower's for a loan), and the
/// refusals that take the reader's offline access away.
pub(in crate::api) async fn close<T>(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    readable: &Readable,
    result: Result<T, Stop>,
) -> Result<T, Stop> {
    let loan = readable.loan.as_ref().map(|(loan, _)| loan);
    let closed = match result {
        Ok(value) => {
            async {
                if let Some((_, lender)) = &readable.loan {
                    current(api, lender).await?;
                }
                current(api, reader).await?;
                Ok(value)
            }
            .await
        }
        Err(stop) => Err(stop),
    };
    match closed {
        Ok(value) => Ok(value),
        Err(stop) => Err(refused_access(api, reader, book, loan, stop).await),
    }
}
