use std::sync::Arc;

use axum::http::Method;
use axum::response::Response;
use wordperch_contract::types::{
    OutsideProgress, OutsideSource, OutsideSourceOrder, OutsideSourceSwitch, OutsideSources,
};
use wordperch_plugins_api::host::Host as _;
use wordperch_sources_api::source::About;
use wordperch_sources_api::{Sources as _, Subject};
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::{Call, Stop, ok, sent_from_here};
use super::agreeing::{self, Word};
use super::looking::{Asked, allowed, ordered, writers};
use super::said;
use crate::Services;

const LARGEST: usize = 64 * 1024;
const INVALID: &str = "invalid_source_order";

#[derive(Debug, Clone)]
pub(in crate::api) enum Action {
    Look,
    Order(String),
    Choose(String),
}

pub(in crate::api) fn route(method: &Method, local: &str) -> Option<Action> {
    let rest = local.strip_prefix("admin/sources")?;
    if let Some(id) = rest.strip_prefix("/plugins/") {
        let id = super::super::segment(id)?;
        return (*method == Method::PUT).then_some(Action::Choose(id));
    }
    match (method, rest) {
        (&Method::GET, "") => Some(Action::Look),
        (&Method::PUT, _) => Some(Action::Order(super::super::segment(rest.strip_prefix('/')?)?)),
        _ => None,
    }
}

pub(in crate::api) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    action: Action,
) -> Result<Response, Stop> {
    let sources = match api.plugin_host().await {
        Some(host) => host.sources(),
        None => Vec::new(),
    };
    match action {
        Action::Look => {}
        Action::Order(subject) => {
            sent_from_here(api, &call.parts)?;
            let subject = [Subject::People, Subject::Books]
                .into_iter()
                .find(|one| one.name() == subject);
            let subject = subject.ok_or(Stop::Fail(Error::Failure("source_not_found")))?;
            let asked: OutsideSourceOrder = call.json(LARGEST, INVALID).await?;
            reorder(api, subject, &sources, asked.order).await?;
        }
        Action::Choose(id) => {
            sent_from_here(api, &call.parts)?;
            let wanted: OutsideSourceSwitch = call.json(LARGEST, "invalid_source_switch").await?;
            let word = if wanted.on { Word::AllItAsks } else { Word::Off };
            if !Box::pin(agreeing::choose(api, &id, word)).await? {
                return Err(Stop::Fail(Error::Failure("source_not_found")));
            }
        }
    }
    Ok(ok(&shown(api, sources).await?))
}

pub(super) async fn reorder<S: Services>(
    api: &Arc<Api<S>>,
    subject: Subject,
    sources: &[Asked],
    order: Vec<String>,
) -> Result<(), Stop> {
    let known = |id: &String| sources.iter().any(|source| source.introduction().id == *id);
    let mut once = order.clone();
    once.sort();
    once.dedup();
    if once.len() != order.len() || !order.iter().all(known) {
        return Err(Stop::Fail(Error::Failure(INVALID)));
    }
    api.db(move |store| store.write(|tx| Ok(S::Sources::set_order(tx, subject, &order)?)))
        .await?;
    api.adding.sources_changed();
    said::again(api).await?;
    Ok(())
}

fn row(source: &Asked, about: Option<&About>, on: &[String]) -> OutsideSource {
    let introduction = source.introduction();
    OutsideSource {
        id: introduction.id.clone(),
        name: introduction.name.clone(),
        on: on.contains(&introduction.id),
        supplies: about.map_or_else(Vec::new, |about| about.supplies.clone()),
        hosts: Some(hosts(&introduction.asks)),
    }
}

fn hosts(asks: &[String]) -> Vec<String> {
    let hosts = asks.iter().filter_map(|asked| asked.strip_prefix("network:"));
    hosts.map(str::to_owned).collect()
}

pub(super) async fn shown<S: Services>(api: &Arc<Api<S>>, sources: Vec<Asked>) -> Result<OutsideSources, Stop> {
    let people = ordered(api, Subject::People, sources.clone()).await?;
    let books = ordered(api, Subject::Books, sources).await?;
    let on: Vec<Asked> = allowed(api, people.iter().chain(&books).cloned().collect()).await?;
    let on: Vec<String> = on.iter().map(|one| one.introduction().id.clone()).collect();
    let asking: Vec<Asked> = people
        .iter()
        .filter(|one| on.contains(&one.introduction().id))
        .cloned()
        .collect();
    let progress = api
        .db(move |store| {
            store.read(|db| {
                let introductions: Vec<_> = asking.iter().map(|source| source.introduction()).collect();
                Ok(S::Sources::progress(db, &writers::<S>(db)?, &introductions, now())?)
            })
        })
        .await?;
    let count = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
    Ok(OutsideSources {
        people: people
            .iter()
            .map(|one| row(one, one.introduction().people.as_ref(), &on))
            .collect(),
        books: books
            .iter()
            .map(|one| row(one, one.introduction().books.as_ref(), &on))
            .collect(),
        authors: OutsideProgress {
            total: count(progress.writers),
            waiting: count(progress.waiting),
            found: count(progress.found),
        },
    })
}
