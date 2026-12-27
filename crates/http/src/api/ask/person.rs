use crate::hosts::Choice;
use std::sync::Arc;
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::assistant::offer::{Bound, Offer, OfferCalls as _};
use wordperch_intelligence_api::returning::ReturningCalls as _;

use axum::http::request::Parts;
use axum::response::Response;
use serde_json::Value;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ask::Asked;
use wordperch_intelligence_api::rules::{ask as asking, xray};
use wordperch_store::Error;

use super::super::Api;
use super::super::account::{Call, Stop, early, ok, token};
use super::super::book::with_book_titled;
use super::super::catalog::reader;
use super::super::reading::param;
use super::super::running::{self, Calls};
use super::super::tv::lent;
use super::{Description, answered, checked, choose, read_current, refused, scope_of, write_request};
use crate::Services;
use crate::api::access::Token;

async fn person<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
    book: &str,
    name: &str,
    describe: Option<Description>,
) -> Result<Value, Stop> {
    let clean = utf16::trim(name).to_owned();
    if !(2..=80).contains(&utf16::utf16_len(&clean)) || clean.chars().any(utf16::is_iso_control) {
        return Err(refused("invalid_xray"));
    }
    let reader = reader(api, token, display).await?;
    let (_, edition, scope) = scope_of(api, &reader, book).await?;
    let person = xray::xray_person(&scope, &clean);
    let choice = if person.total > 0 {
        let found = choose(api, &reader, Some(book), "xray", None, None).await;
        if describe.is_none() {
            found.ok().flatten()
        } else {
            found?
        }
    } else {
        None
    };
    let mut out = serde_json::to_value(&person).map_err(|_| Error::Internal("the person couldn't be written"))?;
    let (about, offered) = match (choice, describe) {
        (None, Some(_)) => return Err(refused("intelligence_conflict")),
        (None, None) => (Value::Null, Value::Null),
        (Some(choice), describe) => {
            let calls = Calls {
                api: Arc::clone(api),
                reader,
                book: book.to_owned(),
                edition,
                scope: Arc::new(scope),
                note: None,
            };
            let made = offer_for(&calls, &choice, &clean)?;
            match describe {
                None => (Value::Null, serde_json::to_value(&made).unwrap_or_default()),
                Some(request) if request.offer != made => return Err(refused("intelligence_conflict")),
                Some(request) => {
                    lent::begin(api, &calls.reader, &request.operation_id, choice.gate().route.by_use).await?;
                    let about = described(api, &calls, &choice, (&clean, person.kind), &request.operation_id).await?;
                    (about, Value::Null)
                }
            }
        }
    };
    if let Value::Object(map) = &mut out {
        map.insert("about".into(), about);
        map.insert("offer".into(), offered);
    }
    Ok(out)
}

fn offer_for<S: Services>(calls: &Calls<S>, choice: &Choice<S>, clean: &str) -> Result<Offer, Stop> {
    let last = calls
        .scope
        .passages
        .last()
        .ok_or(Error::Internal("a person counted with no passages"))?;
    let grant = &calls.reader.grant;
    let session = S::AiOffer::session(&grant.id, grant.display, &grant.session()?);
    let bound = Bound {
        session: &session,
        book: &calls.book,
        name: clean,
        edition: &calls.edition,
        href: &last.href,
        end: last.end,
        profile: &choice.profile(),
        preferences: choice.gate().preferences,
        privacy: choice.gate().book,
    };
    Ok(S::AiOffer::offer(choice.model(), &bound))
}

async fn described<S: Services>(
    api: &Arc<Api<S>>,
    calls: &Calls<S>,
    choice: &Choice<S>,
    (clean, kind): (&str, &str),
    operation: &str,
) -> Result<Value, Stop> {
    let question = if kind == "place" {
        format!("What is {clean}?")
    } else {
        format!("Who is {clean}?")
    };
    let tasks = running::tasks(api)?;
    let asked = Asked::Pending(Box::new(asking::for_model(&calls.scope, &question, None).pointing()));
    let about = answered(
        calls,
        Some(&tasks),
        asked,
        Some(choice),
        ("xray", Some(clean), Some(operation)),
    )
    .await?;
    with_book_titled(api, &calls.reader, &calls.book).await?;
    checked(api, calls, Some(choice)).await?;
    let (edition, scope) = (calls.edition.clone(), Arc::clone(&calls.scope));
    let about = read_current(api, &calls.reader, move |db, _| {
        let ahead = S::AiReturning::later(db, &edition, &scope)?;
        Ok(S::AiReturning::standing(about, &scope, &ahead))
    })
    .await?
    .ok_or(Error::Failure(asking::UNANSWERED))?;
    Ok(serde_json::to_value(&about).map_err(|_| Error::Internal("the description couldn't be written"))?)
}

pub(super) async fn person_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let name = param(parts, "name").unwrap_or_default();
    Ok(ok(&person(api, token, display, &book, &name, None).await?))
}

pub(super) async fn describe_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let (token, input): (_, Description) = write_request(api, call, display, "invalid_xray").await?;
    if !wordperch_core::reading::shared::is_uuid(&input.operation_id) {
        return Err(refused("invalid_xray"));
    }
    let name = input.name.clone();
    Ok(ok(&person(api, token, display, &book, &name, Some(input)).await?))
}
