#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use std::sync::{Arc, LazyLock};
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_reading_api::account::Account as _;

use regex::Regex;
use rusqlite::OptionalExtension as _;
use serde::Serialize;
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::{Book, Query};
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::book::with_book;
use super::super::browse::{ShelfBook, missing, shelf_book};
use super::super::catalog::{Reader, with_upstream};
use super::super::prepare;
use super::page::facts;
use crate::Services;

#[derive(Debug, Serialize)]
pub(super) struct NextIssue {
    book: Option<ShelfBook>,
    skipped: Vec<i64>,
}

const NONE: NextIssue = NextIssue {
    book: None,
    skipped: Vec::new(),
};

fn skipped(from: Option<f64>, to: Option<f64>, missing: &[i64]) -> Vec<i64> {
    let (Some(from), Some(to)) = (from, to) else {
        return Vec::new();
    };
    if to <= from {
        return Vec::new();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "an issue number is compared with a decimal as a double"
    )]
    let mut between: Vec<i64> = missing
        .iter()
        .copied()
        .filter(|n| (*n as f64) > from && (*n as f64) < to)
        .collect();
    between.sort_unstable();
    between
}

fn series_order(numbers: &[Option<f64>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..numbers.len()).collect();
    order.sort_by(|a, b| match (numbers[*a], numbers[*b]) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    });
    order
}

fn decimal(text: &str) -> Option<f64> {
    static DECIMAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?[fFdD]?$").unwrap_or_else(|_| unreachable!())
    });
    if !DECIMAL.is_match(text) {
        return None;
    }
    text.trim_end_matches(['f', 'F', 'd', 'D']).parse().ok()
}

fn issue_number(text: Option<&str>) -> Option<f64> {
    let text = utf16::trim(text?);
    decimal(utf16::trim(text.strip_prefix('#').unwrap_or(text))).filter(|n| n.is_finite())
}

fn comic_issue_number(book: &Book, series: &str) -> Option<f64> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^[ \t\n\x0B\x0C\r]*(?:#|no\.?|vol\.?|issue)?[ \t\n\x0B\x0C\r]*([0-9]+(?:\.[0-9]+)?)")
            .unwrap_or_else(|_| unreachable!())
    });
    let name = utf16::trim(series).to_lowercase();
    let in_series = book
        .series_name
        .as_deref()
        .is_some_and(|s| utf16::trim(s).to_lowercase() == name);
    let title = utf16::trim(&book.title);
    let rest = title
        .to_lowercase()
        .starts_with(&name)
        .then(|| utf16::substring(title, utf16::utf16_len(&name), utf16::utf16_len(title)))
        .flatten();
    if !in_series && rest.is_none() {
        return None;
    }
    if let Some(number) = book.number.filter(|n| n.is_finite() && *n > 0.0) {
        return Some(number);
    }
    let text = rest.unwrap_or_else(|| title.rsplit(' ').next().unwrap_or(title).to_owned());
    NUMBER.captures(&text)?.get(1)?.as_str().parse().ok()
}

pub(super) async fn next_issue<S: Services>(api: &Arc<Api<S>>, reader: &Reader, id: &str) -> Result<NextIssue, Stop> {
    with_book(api, reader, id).await?;
    let facts = facts(api, reader, id).await?;
    let p = reader.grant.id.clone();
    let hide = api
        .db(move |store| {
            store.read(|db| {
                Ok(S::ReadingAccount::preferences(db, &p)?
                    .values
                    .get("library.missingVolumes")
                    .is_some_and(|v| v == "hide"))
            })
        })
        .await?;
    let Some(facts) = facts.filter(|f| f.shelf.len() > 1) else {
        return comic(api, reader, id, hide).await;
    };
    let numbers: Vec<Option<f64>> = facts.rows.iter().map(|b| b.number).collect();
    let order = series_order(&numbers);
    let Some(at) = order.iter().position(|i| facts.rows[*i].id == id) else {
        return Ok(NONE);
    };
    let Some(next) = order.get(at + 1).copied() else {
        return Ok(NONE);
    };
    let skipped = if hide {
        Vec::new()
    } else {
        skipped(numbers[order[at]], numbers[next], &missing(&numbers, None))
    };
    Ok(NextIssue {
        book: facts.shelf.get(next).cloned(),
        skipped,
    })
}

async fn comic<S: Services>(api: &Arc<Api<S>>, reader: &Reader, id: &str, hide: bool) -> Result<NextIssue, Stop> {
    let (r, b) = (reader.clone(), id.to_owned());
    let digest: Option<String> = api
        .db(move |store| {
            store.read(|db| {
                if !prepare::still::<S>(db, &r)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let Some(summary) =
                    S::LibraryCatalogStates::summaries(db, &r.grant.id, std::slice::from_ref(&b))?.remove(&b)
                else {
                    return Ok(None);
                };
                Ok(db
                    .query_row(
                        "SELECT source_sha256 FROM reading_edition WHERE id=?",
                        [&summary.edition],
                        |row| row.get::<_, Option<String>>(0),
                    )
                    .optional()?
                    .flatten())
            })
        })
        .await?;
    let Some(digest) = digest.filter(|d| d.len() == 64 && d.bytes().all(|c| matches!(c, b'a'..=b'f' | b'0'..=b'9')))
    else {
        return Ok(NONE);
    };
    let Some((series, number)) = prepare::comic_issue(api, &digest).await? else {
        return Ok(NONE);
    };
    let Some(number) = issue_number(number.as_deref()) else {
        return Ok(NONE);
    };
    let upstream = with_upstream(api, reader).await?;
    let view = upstream.view::<S>(&reader.connection);
    let (p, c, b) = (reader.grant.id.clone(), reader.connection.clone(), id.to_owned());
    let libraries = upstream.libraries.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let states = S::LibraryCatalogStates::reading_states(db, &p, &c)?;
                let query = Query {
                    text: Some(series.clone()),
                    except: Some(vec![b]),
                    sort: "series".into(),
                    limit: 500,
                    ..Query::default()
                };
                let rows = S::LibraryCatalogQuery::view_books(&view, db, &query)?.rows;
                let numbered: Vec<(&Book, f64)> = rows
                    .iter()
                    .filter_map(|book| comic_issue_number(book, &series).map(|n| (book, n)))
                    .collect();
                let next = numbered
                    .iter()
                    .filter(|(_, n)| *n > number)
                    .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.position.cmp(&b.0.position)));
                let skipped = match next {
                    Some((_, to)) if !hide => {
                        let mut owned: Vec<Option<f64>> = numbered.iter().map(|(_, n)| Some(*n)).collect();
                        owned.push(Some(number));
                        skipped(Some(number), Some(*to), &missing(&owned, None))
                    }
                    _ => Vec::new(),
                };
                Ok(NextIssue {
                    book: next.map(|(book, _)| shelf_book(book, &libraries, states.get(&book.id))),
                    skipped,
                })
            })
        })
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_issue_numbers() {
        assert_eq!(issue_number(Some(" #2 ")), Some(2.0));
        assert_eq!(issue_number(Some("002")), Some(2.0));
        assert_eq!(issue_number(Some("2.5")), Some(2.5));
        assert_eq!(issue_number(Some("1d")), Some(1.0));
        assert_eq!(issue_number(Some("Annual")), None);
        assert_eq!(issue_number(Some("NaN")), None);
        assert_eq!(issue_number(None), None);
    }

    #[test]
    fn skips_only_the_missing_between() {
        assert_eq!(skipped(Some(2.0), Some(5.0), &[3, 4, 6]), [3, 4]);
        assert_eq!(skipped(Some(5.0), Some(2.0), &[3]), Vec::<i64>::new());
        assert_eq!(skipped(None, Some(2.0), &[1]), Vec::<i64>::new());
    }

    #[test]
    fn orders_numbered_books_first() {
        assert_eq!(series_order(&[None, Some(2.0), Some(1.0), None]), [2, 1, 0, 3]);
    }
}
