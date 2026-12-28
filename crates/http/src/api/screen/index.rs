use std::sync::{Arc, PoisonError, Weak};
use std::time::{Duration, Instant};

use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_plugins_api::host::{Host as _, PluginVideo};
use wordperch_store::{Error, now};
use wordperch_video_api::{Failure, Index as _};

use super::rounds::{Missed, Rounds};
use super::{installed, measure};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::plugins::folders;

const AT_MOST: Duration = Duration::from_mins(5);
const BETWEEN_SEARCHES: Duration = Duration::from_secs(5);

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    let (mut seen, mut films) = (None, 0);
    let mut rounds = Rounds::new();
    let asked = Arc::clone(&api.upgrade()?.screen.look);
    loop {
        let host = api.upgrade()?.plugin_host().await?;
        let (change, moved) = (host.next_change(seen), host.next_films(films));
        drop(host);
        tokio::select! {
            next = change => {
                seen = Some(next?);
                rounds.ask();
                continue;
            }
            next = moved => {
                films = next?;
                rounds.ask();
                continue;
            }
            () = asked.notified() => {
                rounds.ask();
                continue;
            }
            () = rounds.due() => {}
        }
        let api = api.upgrade()?;
        let all = rounds.lists();
        match plugins(&api, all).await {
            Ok(there) => rounds.go(all, there, |plugin| look(Arc::clone(&api), plugin)),
            Err(stop) => {
                tracing::warn!(why = said(&stop), "the video plugins could not be listed");
                rounds.unlisted();
            }
        }
    }
}

pub(super) enum Trouble {
    Failed(Failure),
    Late,
    Stopped(Stop),
}

impl From<Stop> for Trouble {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        Self::Stopped(error.into())
    }
}

impl Trouble {
    fn said(&self) -> String {
        match self {
            Self::Failed(failure) => failure.to_string(),
            Self::Late => "it took too long to answer".to_owned(),
            Self::Stopped(stop) => said(stop),
        }
    }
}

fn said(stop: &Stop) -> String {
    match stop {
        Stop::Fail(error) => error.to_string(),
        Stop::Library(code) => (*code).to_owned(),
        Stop::Reply(reply) => reply.status().to_string(),
    }
}

pub(super) async fn plugins<S: Services>(api: &Arc<Api<S>>, tidy: bool) -> Result<Vec<(String, PluginVideo)>, Stop> {
    let Some(host) = api.plugin_host().await else {
        return Ok(Vec::new());
    };
    if tidy {
        let kept = host
            .list()
            .map_err(|_| Error::Internal("the plugins could not be listed"))?;
        let kept: Vec<String> = kept.into_iter().map(|plugin| plugin.id).collect();
        api.db(move |store| store.write(|tx| S::Video::keep_only(tx, &kept)))
            .await?;
    }
    let there = installed(api, None).await?.into_iter();
    Ok(there.map(|plugin| (plugin.id.clone(), plugin)).collect())
}

pub(super) async fn look<S: Services>(api: Arc<Api<S>>, plugin: PluginVideo) -> Result<(), Missed> {
    let result = async {
        one(&api, &plugin).await?;
        measure::plugin(&api, &plugin).await
    };
    result.await.map_err(|unread| {
        let wait = match &unread {
            Trouble::Failed(Failure::Busy(Some(seconds))) => Duration::from_secs(u64::from(*seconds)),
            Trouble::Failed(_) | Trouble::Late | Trouble::Stopped(_) => Duration::ZERO,
        };
        tracing::warn!(
            plugin = plugin.id,
            why = unread.said(),
            "what a video plugin has could not be read"
        );
        Missed { wait }
    })
}

pub(super) async fn missed<S: Services>(api: &Arc<Api<S>>, sources: &[String]) {
    api.screen.look.notify_one();
    {
        let mut last = api.screen.missed.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|last| last.elapsed() < BETWEEN_SEARCHES) {
            return;
        }
        *last = Some(Instant::now());
    }
    let Some(plugins) = api.running_plugins().await else {
        return;
    };
    if let Err(stop) = folders::look_again(&plugins, sources.to_vec()).await {
        tracing::warn!(why = said(&stop), "the folders with films could not be looked at again");
    }
}

async fn one<S: Services>(api: &Arc<Api<S>>, plugin: &PluginVideo) -> Result<(), Trouble> {
    let id = plugin.id.clone();
    let known = api
        .db(move |store| {
            store.write(|tx| {
                let admins = S::AccountsAdminTrust::linked_accounts(tx)?;
                S::Video::begin(tx, &id, &admins, now())?;
                S::Video::known(tx, &id)
            })
        })
        .await?;
    let changes = tokio::time::timeout(AT_MOST, S::Video::gather(plugin.source.as_ref(), &known))
        .await
        .map_err(|_| Trouble::Late)?
        .map_err(Trouble::Failed)?;
    let id = plugin.id.clone();
    api.db(move |store| {
        store.write(|tx| {
            S::Video::change(tx, &id, &changes, now())?;
            S::Video::finish(tx, &id, now())
        })
    })
    .await?;
    Ok(())
}
