use std::sync::Arc;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::loans::Loans as _;

use wordperch_kavita_api::Failure;
use wordperch_library_api::catalog::query;
use wordperch_library_api::loans::{Loan, Reason};
use wordperch_library_api::offline;
use wordperch_store::{Error, now};

use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::book::{Order, Own, forget, own_copy, refused, remember};
use crate::api::catalog::{Reader, Upstream, current, library_failed, scheduled, with_upstream};

pub(in crate::api) struct Readable<K> {
    pub(in crate::api) copy: String,
    pub(in crate::api) upstream: Upstream<K>,
    pub(in crate::api) series: String,
    pub(in crate::api) chapter: String,
    pub(in crate::api) title: String,
    pub(in crate::api) own: bool,
    order: Order,
    loan: Option<(Loan, Reader)>,
}

impl<K: wordperch_kavita_api::client::Client> Readable<K> {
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

    pub(in crate::api) fn account<'a>(&'a self, _reader: &'a Reader) -> &'a Reader {
        &self.upstream.source
    }
}

pub(in crate::api) async fn action_failed<S: Services>(
    api: &Arc<Api<S>>,
    readable: &Readable<S::KavitaClient>,
    reader: &Reader,
    code: &'static str,
) -> Stop {
    if code == "upstream_not_found" {
        return refused("book_not_found");
    }
    library_failed(api, readable.account(reader), code).await
}

pub(in crate::api) async fn open<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> Result<Readable<S::KavitaClient>, Stop> {
    let opened = async {
        let (p, b) = (reader.grant.id.clone(), book.to_owned());
        let loan = api
            .db(move |store| store.write(|tx| S::LibraryLoans::open(tx, &p, &b, now())))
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

fn readable<K>(own: Own<K>, order: Order, mine: bool, loan: Option<(Loan, Reader)>) -> Readable<K> {
    Readable {
        copy: own.copy,
        upstream: own.upstream,
        series: own.series.id,
        chapter: own.chapter,
        title: own.title,
        own: mine,
        order,
        loan,
    }
}

async fn with_loan<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    loan: Loan,
) -> Result<Readable<S::KavitaClient>, Stop> {
    let (own, order, lender) = lent_copy(api, reader, &loan).await?;
    Ok(readable(own, order, false, Some((loan, lender))))
}

pub(in crate::api) async fn lent_copy<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    loan: &Loan,
) -> Result<(Own<S::KavitaClient>, Order, Reader), Stop> {
    let age = with_upstream(api, reader).await?.age;
    let (b, c) = (loan.book.clone(), reader.connection.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogQuery::book(db, &c, &b)?)))
        .await?;
    if let Some(listed) = &listed {
        let view = query::View {
            sources: vec![query::Scope {
                connection: reader.connection.clone(),
                sections: vec![
                    query::resolve(&reader.connection, &listed.library_id)
                        .map_or(String::new(), |(_, id)| id.to_owned()),
                ],
                age,
            }],
        };
        if !S::LibraryCatalogQuery::view_allows(&view, listed) {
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

pub(in crate::api) async fn lost<S: Services>(api: &Arc<Api<S>>, loan: &Loan, stop: Stop) -> Stop {
    if matches!(stop, Stop::Fail(Error::Failure("book_not_found" | "download_denied")))
        && let Err(other) = end_loan(api, loan).await
    {
        return other;
    }
    stop
}

async fn end_loan<S: Services>(api: &Arc<Api<S>>, loan: &Loan) -> Result<(), Stop> {
    let loan = loan.clone();
    Ok(api
        .db(move |store| store.write(|tx| S::LibraryLoans::end(tx, &loan, Reason::LenderLostAccess, now())))
        .await?)
}

async fn refused_access<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    loan: Option<&Loan>,
    stop: Stop,
) -> Stop {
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

pub(in crate::api) async fn close<S: Services, T>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &Readable<S::KavitaClient>,
    result: Result<T, Stop>,
) -> Result<T, Stop> {
    let loan = readable.loan.as_ref().map(|(loan, _)| loan);
    let closed = match result {
        Ok(value) => {
            async {
                if let Some((_, lender)) = &readable.loan {
                    current(api, lender).await?;
                }
                current(api, &readable.upstream.source).await?;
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
