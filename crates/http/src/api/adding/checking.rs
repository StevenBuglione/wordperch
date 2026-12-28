use std::sync::Arc;
use std::time::Duration;

use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_folders_api::adding::{Added, Adding as _, Check, Reason, State, There};
use wordperch_library_api::catalog::query::{QueryCalls as _, View};
use wordperch_library_api::works::Works as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_store::now;

use super::super::account::{Stop, personal};
use super::super::support::language;
use super::super::{Api, catalog, prepare};
use super::fitting::{self, Unreachable};
use super::looking::{self, Looking};
use super::shown::at;
use super::{asking, library};
use crate::Services;

const ANSWER_WITHIN: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_mins(1);
const TIDY_EVERY: u32 = 60;

#[derive(Debug, Default)]
pub(in crate::api) struct Checking {
    one: tokio::sync::Mutex<()>,
    pub(super) unreachable: Unreachable,
    pub(super) looking: Looking,
}

impl Checking {
    pub(in crate::api) fn ai_agreed(&self) {
        self.looking.advice.nudge();
    }

    pub(in crate::api) fn sources_changed(&self) {
        self.looking.sources_changed();
    }
}

pub(super) async fn view<S: Services>(api: &Arc<Api<S>>, reader: Option<catalog::Reader>) -> Option<View> {
    let reader = reader?;
    let found = tokio::time::timeout(ANSWER_WITHIN, Box::pin(catalog::combined(api, &reader))).await;
    Some(found.ok()?.ok()?.view())
}

fn elsewhere<S: Services>(
    db: &Connection,
    view: Option<&View>,
    digest: &str,
) -> wordperch_store::Result<Option<String>> {
    let Some(view) = view else { return Ok(None) };
    let mut works = Vec::new();
    for work in S::ReadingEdition::series_with(db, digest)? {
        works.push(S::LibraryWorks::canonical(db, &work)?);
    }
    Ok(S::LibraryCatalogQuery::view_visible_books(view, db, &works)?
        .into_iter()
        .next())
}

fn sections<S: Services>(db: &Connection, reader: &str) -> wordperch_store::Result<Vec<String>> {
    Ok(catalog::native::sections::<S>(db, reader)?
        .into_iter()
        .map(|section| section.id)
        .collect())
}

pub(super) async fn already_there<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    digest: &str,
) -> Result<Option<There>, Stop> {
    let view = view(api, asking(api, parts).await).await;
    let digest = digest.to_owned();
    personal(api, parts, false, false, move |db, grant, _| {
        if let Some(entry) = S::Adding::there(db, &sections::<S>(db, &grant.id)?, &digest)? {
            return Ok(Some(There::Entry(entry)));
        }
        Ok(elsewhere::<S>(db, view.as_ref(), &digest)?.map(There::Book))
    })
    .await
}

pub(super) async fn begin<S: Services>(api: &Arc<Api<S>>, parts: &Parts, person: String, id: String) {
    let (reader, language) = (asking(api, parts).await, language(parts));
    let api = Arc::clone(api);
    tokio::spawn(async move { check(&api, reader, person, id, language).await });
}

async fn check<S: Services>(
    api: &Arc<Api<S>>,
    reader: Option<catalog::Reader>,
    person: String,
    id: String,
    language: Language,
) {
    let view = view(api, reader).await;
    let seen = view.clone();
    let one = api.adding.one.lock().await;
    let (places, owner, file) = (api.places(), person.clone(), id.clone());
    let checked = api
        .db(move |store| {
            let now = now();
            let sections = store.read(|db| sections::<S>(db, &owner))?;
            S::Adding::check(
                store,
                at(&places, &owner, now),
                &file,
                &Check {
                    sections: &sections,
                    elsewhere: &|db, digest| elsewhere::<S>(db, view.as_ref(), digest),
                    library: &|db, audience| library::<S>(db, &owner, audience, now, language),
                },
            )
        })
        .await;
    drop(one);
    match checked {
        Ok(item) if item.state == State::Added => {
            let audience = item.audience;
            settle(api, &person, seen, item).await;
            api.it_changed_by_itself(Some(&person), audience);
        }
        Ok(_) | Err(wordperch_store::Error::Failure("added_book_not_found")) => {}
        Err(error) => {
            tracing::warn!(%error, "An added book could not be checked");
            give_up(api, person, id).await;
        }
    }
}

async fn settle<S: Services>(api: &Arc<Api<S>>, person: &str, seen: Option<View>, item: Added) {
    api.added_changed();
    if catalog::native::list(api, person).await.is_err() {
        tracing::warn!("An added book is not listed yet");
        return;
    }
    api.adding.looking.nudge();
    if let Some(view) = seen
        && fitting::fit_in(api, person, view, vec![item]).await.is_err()
    {
        tracing::warn!("An added book is not fitted in yet");
    }
}

async fn give_up<S: Services>(api: &Arc<Api<S>>, person: String, id: String) {
    let places = api.places();
    let given_up = api
        .db(move |store| store.write(|tx| S::Adding::give_up(tx, at(&places, &person, now()), &id, Reason::Server)))
        .await;
    if let Err(error) = given_up {
        tracing::warn!(%error, "An added book could not be given up");
    }
}

pub(in crate::api) fn start<S: Services>(api: &Arc<Api<S>>) {
    looking::start(api);
    let current = Arc::downgrade(api);
    tokio::spawn(async move {
        let mut round = 0;
        loop {
            tokio::time::sleep(if round == 0 { Duration::from_secs(5) } else { LOOK_AGAIN }).await;
            let Some(api) = current.upgrade() else {
                return;
            };
            check_waiting(&api).await;
            if round % TIDY_EVERY == 0 {
                tidy(&api).await;
            }
            round = round.wrapping_add(1).max(1);
        }
    });
}

pub(super) async fn check_waiting<S: Services>(api: &Arc<Api<S>>) {
    let waiting = api.db(|store| store.read(S::Adding::waiting)).await;
    for (person, id) in waiting.unwrap_or_default() {
        check(api, None, person, id, Language::English).await;
    }
}

pub(in crate::api) async fn tidy<S: Services>(api: &Arc<Api<S>>) {
    let (places, state) = (api.places(), Arc::clone(api));
    let tidied = api
        .db(move |store| {
            S::Adding::tidy(store, &places, now(), &|db, leaving| {
                prepare::clear::<S>(&state, db, leaving)
            })
        })
        .await;
    if let Err(error) = tidied {
        tracing::warn!(%error, "Files of removed books could not be tidied away");
    }
}
