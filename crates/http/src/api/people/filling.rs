use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use wordperch_content::helper::{Helper, HelperError};
use wordperch_content::picture;
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::client::Client;
use wordperch_library_api::people::{Kept, PORTRAIT_AGAIN_SECONDS, People as _, Person, Picture, PortraitFiles as _};
use wordperch_store::{Error, now};
use zeroize::Zeroizing;

use super::super::Api;
use super::opened::Opened;
use crate::Services;

const ASKED_AGAIN: Duration = Duration::from_hours(1);
const FAILURES_IN_A_ROW: u32 = 3;
const UNSUPPORTED: &str = "upstream_unsupported";
const NOT_FOUND: &str = "upstream_not_found";

#[derive(Debug, Default)]
pub(in crate::api) struct State {
    pub(super) asked: Mutex<HashMap<(String, String), Instant>>,
    pub(super) filling: tokio::sync::Mutex<()>,
    pub(super) arranging: tokio::sync::Mutex<()>,
    pub(super) agreed: Arc<tokio::sync::Notify>,
    pub(in crate::api) opened: Opened,
}

impl State {
    fn due(&self, who: (String, String)) -> bool {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.retain(|_, at| at.elapsed() < ASKED_AGAIN);
        if asked.contains_key(&who) {
            return false;
        }
        asked.insert(who, Instant::now());
        true
    }
}

pub(in crate::api) struct Asking<K> {
    library: K,
    connection: String,
    principal: String,
    key: Zeroizing<String>,
}

impl<K> Asking<K> {
    pub(in crate::api) fn new(library: K, connection: &str, principal: &str, key: Zeroizing<String>) -> Self {
        Self {
            library,
            connection: connection.to_owned(),
            principal: principal.to_owned(),
            key,
        }
    }
}

pub(in crate::api) fn refresh<S: Services>(api: &Arc<Api<S>>, asking: Asking<S::KavitaClient>) {
    if !api.people.due((asking.connection.clone(), asking.principal.clone())) {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let _one_at_a_time = api.people.filling.lock().await;
        if let Err(error) = fill(&api, &asking).await {
            tracing::warn!(%error, "What the library says about its writers could not be kept");
        }
    });
}

pub(super) async fn fill<S: Services>(
    api: &Arc<Api<S>>,
    asking: &Asking<S::KavitaClient>,
) -> wordperch_store::Result<()> {
    let connection = asking.connection.clone();
    let people = match asking.library.people(&asking.key).await {
        Ok(people) => people,
        Err(Failure(UNSUPPORTED)) => {
            return api
                .db(move |store| store.write(|tx| Ok(S::LibraryPeople::library_silent(tx, &connection)?)))
                .await;
        }
        Err(Failure(reason)) => {
            tracing::info!(reason, "The library could not be asked about its writers");
            return Ok(());
        }
    };
    let pictured: Vec<String> = people
        .iter()
        .filter(|person| person.has_portrait)
        .map(|person| person.id.clone())
        .collect();
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                S::LibraryPeople::library_said(tx, &connection, &people, now())?;
                Ok(S::LibraryPeople::library_portraits(tx, &connection)?)
            })
        })
        .await?;
    portraits(api, asking, pictured, &kept).await?;
    let files = S::LibraryPortraits::new(&api.config.assets);
    api.db(move |store| {
        let used =
            store.read(|db| -> wordperch_store::Result<Vec<String>> { Ok(S::LibraryPeople::portrait_files(db)?) })?;
        if let Err(error) = files.keep_only(&used) {
            tracing::warn!(%error, "Portraits nobody uses could not be removed");
        }
        Ok(())
    })
    .await
}

async fn portraits<S: Services>(
    api: &Arc<Api<S>>,
    asking: &Asking<S::KavitaClient>,
    pictured: Vec<String>,
    kept: &HashMap<String, Kept>,
) -> wordperch_store::Result<()> {
    let Some(helper) = api.prepare.helper.clone() else {
        return Ok(());
    };
    let files = S::LibraryPortraits::new(&api.config.assets);
    let recent = now() - PORTRAIT_AGAIN_SECONDS;
    let mut failed = 0;
    for person in pictured {
        let known = kept.get(&person);
        let held = known
            .and_then(|kept| kept.version.clone())
            .filter(|version| files.has(version));
        let settled = known.is_some_and(|kept| kept.version.is_none() || held.is_some());
        if settled && known.is_some_and(|kept| kept.checked_at > recent) {
            continue;
        }
        let bytes = match asking.library.portrait(&asking.key, &person).await {
            Ok(cover) => cover.bytes,
            Err(Failure(NOT_FOUND)) => Vec::new(),
            Err(Failure(reason)) => {
                failed += 1;
                if failed >= FAILURES_IN_A_ROW {
                    tracing::info!(reason, "The library stopped sending portraits; the rest come later");
                    return Ok(());
                }
                continue;
            }
        };
        failed = 0;
        keep(api, &helper, (&asking.connection, person), held, bytes).await?;
    }
    Ok(())
}

enum Drawing {
    Unchanged,
    Drawn(Option<Picture>),
}

async fn keep<S: Services>(
    api: &Arc<Api<S>>,
    helper: &Helper,
    (connection, id): (&str, String),
    held: Option<String>,
    bytes: Vec<u8>,
) -> wordperch_store::Result<()> {
    let helper = helper.clone();
    let files = S::LibraryPortraits::new(&api.config.assets);
    let work = move || {
        if held.is_some_and(|held| held == picture::version(&bytes)) {
            return Ok(Drawing::Unchanged);
        }
        let drawn = draw(&helper, &bytes).map_err(std::io::Error::other)?;
        if let Some(picture) = &drawn {
            files.keep(picture)?;
        }
        Ok::<_, std::io::Error>(Drawing::Drawn(drawn))
    };
    let drawing = match tokio::task::spawn_blocking(work).await {
        Ok(Ok(drawing)) => drawing,
        Ok(Err(error)) => {
            tracing::warn!(%error, "A portrait could not be drawn");
            return Ok(());
        }
        Err(_) => return Err(Error::Internal("a portrait's drawing stopped")),
    };
    let connection = connection.to_owned();
    api.db(move |store| {
        let person = Person {
            connection: &connection,
            id: &id,
        };
        store.write(|tx| {
            match &drawing {
                Drawing::Unchanged => S::LibraryPeople::library_portrait_checked(tx, person, now())?,
                Drawing::Drawn(drawn) => S::LibraryPeople::keep_library_portrait(tx, person, drawn.as_ref(), now())?,
            }
            Ok(())
        })
    })
    .await
}

pub(super) fn draw(helper: &Helper, bytes: &[u8]) -> Result<Option<Picture>, HelperError> {
    Ok(picture::portrait(helper, bytes)?.map(|drawn| Picture {
        version: drawn.version,
        width: i64::from(drawn.width),
        height: i64::from(drawn.height),
        small: drawn.small,
        large: drawn.large,
    }))
}
