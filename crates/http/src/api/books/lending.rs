use super::super::Api;
use super::super::account::{Call, Stop, early, id_in, ok};
use super::super::annotations::Borrowed;
use super::super::book::opens_own;
use super::super::catalog::{Reader, combined, reader, scheduled};
use super::super::prepare::access::is_link_refused;
use crate::Services;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::loans;
use wordperch_library_api::loans::Loans as _;
use wordperch_store::{Error, now};

use super::{created, in_book, refused, signed_in, write_request};

#[derive(Serialize)]
struct BookLoans {
    enabled: bool,
    borrowed: Option<Borrowed>,
    lent: Vec<Lent>,
    candidates: Vec<loans::Candidate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lent {
    id: String,
    borrower: String,
    due_at: i64,
}

fn lending_on<S: Services>(db: &Connection) -> wordperch_store::Result<bool> {
    Ok(S::AccountsHousehold::setting(db, "lending")?.as_deref() != Some("false"))
}

pub(super) async fn book_loans<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    Ok(ok(&loans_of(api, &reader, book).await?))
}

async fn loans_of<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: String) -> Result<BookLoans, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.clone());
    let now = now();
    let borrowed = api
        .db(move |store| {
            store.write(|tx| {
                let Some(loan) = S::LibraryLoans::open(tx, &p, &b, now)? else {
                    return Ok(None);
                };
                let borrowed = Borrowed {
                    lender: S::LibraryLoans::reader_name(tx, &loan.lender)?,
                    id: loan.id,
                    due_at: loan.due_at,
                    can_renew: !loan.renewed,
                };
                Ok(Some((borrowed, lending_on::<S>(tx)?)))
            })
        })
        .await?;
    if let Some((borrowed, enabled)) = borrowed {
        return Ok(BookLoans {
            enabled,
            borrowed: Some(borrowed),
            lent: Vec::new(),
            candidates: Vec::new(),
        });
    }
    if !opens_own(api, reader, &book).await? {
        return Err(refused("book_not_found"));
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let mine = S::LibraryLoans::lent(tx, &p, &book, now)?;
                let enabled = lending_on::<S>(tx)?;
                let mut except: Vec<&str> = mine.iter().map(|l| l.borrower.as_str()).collect();
                except.push(&p);
                let candidates = if enabled {
                    who_can_read::<S>(tx, S::LibraryLoans::household(tx, &c, &except)?, now)?
                } else {
                    Vec::new()
                };
                let mut lent = Vec::with_capacity(mine.len());
                for loan in &mine {
                    lent.push(Lent {
                        id: loan.id.clone(),
                        borrower: S::LibraryLoans::reader_name(tx, &loan.borrower)?,
                        due_at: loan.due_at,
                    });
                }
                Ok(BookLoans {
                    enabled,
                    borrowed: None,
                    lent,
                    candidates,
                })
            })
        })
        .await?)
}

fn who_can_read<S: Services>(
    db: &Connection,
    household: Vec<loans::Candidate>,
    now: i64,
) -> wordperch_store::Result<Vec<loans::Candidate>> {
    let mut found = Vec::with_capacity(household.len());
    for person in household {
        if !S::AccountsUpstream::sources_of(db, &person.id, now)?.is_empty() {
            found.push(person);
        }
    }
    Ok(found)
}

fn about_the_borrower(stop: Stop) -> Stop {
    if is_link_refused(&stop) {
        refused("invalid_loan")
    } else {
        stop
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LendInput {
    borrower: String,
}

pub(super) async fn lend<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, LendInput) = write_request(api, call, false, 1_000, "invalid_loan").await?;
    let borrower = input.borrower;
    early(id_in(&borrower, 1..=64, "invalid_loan"))?;
    if !api.db(|store| store.read(|db| lending_on::<S>(db))).await? {
        return Err(refused("lending_off"));
    }
    let lender = reader(api, token.clone(), false).await?;
    if borrower == lender.grant.id {
        return Err(refused("invalid_loan"));
    }
    if !opens_own(api, &lender, &book).await? {
        return Err(refused("book_not_found"));
    }
    let target = match scheduled(api, &borrower).await {
        Err(Stop::Fail(Error::Failure(_))) => return Err(refused("invalid_loan")),
        other => other?,
    };
    if opens_own(api, &target, &book).await.map_err(about_the_borrower)? {
        return Err(refused("borrower_has_book"));
    }
    let view = combined(api, &target).await.map_err(about_the_borrower)?.view();
    let (l, b) = (lender.grant.id.clone(), book.clone());
    let allowed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogQuery::view_borrows(&view, db, &l, &b)?)))
        .await?;
    if !allowed {
        return Err(refused("loan_age_limit"));
    }
    let b = book.clone();
    in_book(api, &lender, true, move |db, g, now| {
        let offset = wordperch_core::java::system_offset(now + loans::SECONDS);
        S::LibraryLoans::lend(db, &b, &g.id, &borrower, now, offset)
    })
    .await?;
    let again = reader(api, token, false).await?;
    Ok(created(&loans_of(api, &again, book).await?))
}
