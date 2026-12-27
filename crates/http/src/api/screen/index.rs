use std::sync::{Arc, PoisonError, Weak};
use std::time::{Duration, Instant};

use wordperch_accounts_api::admin_trust::AdminTrust as _;
use wordperch_plugins_api::host::{Host as _, PluginVideo};
use wordperch_store::{Error, now};
use wordperch_video_api::Index as _;

use super::{installed, measure};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::plugins::folders;

const EVERY: Duration = Duration::from_mins(15);
const AT_MOST: Duration = Duration::from_mins(5);
const BETWEEN_LOOKS: Duration = Duration::from_secs(5);
const BETWEEN_SEARCHES: Duration = Duration::from_secs(5);

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    tokio::spawn(watch(Arc::downgrade(api)));
}

async fn watch<S: Services>(api: Weak<Api<S>>) -> Option<()> {
    let (mut seen, mut films) = (None, 0);
    let look = Arc::clone(&api.upgrade()?.screen.look);
    loop {
        let host = api.upgrade()?.plugin_host().await?;
        let (change, moved) = (host.next_change(seen), host.next_films(films));
        drop(host);
        tokio::select! {
            next = change => { seen = Some(next?); }
            next = moved => { films = next?; }
            () = look.notified() => {}
            () = tokio::time::sleep(EVERY) => {}
        }
        let began = Instant::now();
        if let Err(stop) = everything(&api.upgrade()?).await {
            tracing::warn!(
                why = said(&stop),
                "what the video plugins have could not be put in order"
            );
        }
        tokio::time::sleep(BETWEEN_LOOKS.max(began.elapsed())).await;
    }
}

fn said(stop: &Stop) -> String {
    match stop {
        Stop::Fail(error) => error.to_string(),
        Stop::Library(code) => (*code).to_owned(),
        Stop::Reply(reply) => reply.status().to_string(),
    }
}

pub(super) async fn everything<S: Services>(api: &Arc<Api<S>>) -> Result<(), Stop> {
    let Some(host) = api.plugin_host().await else {
        return Ok(());
    };
    let kept = host
        .list()
        .map_err(|_| Error::Internal("the plugins could not be listed"))?;
    let kept: Vec<String> = kept.into_iter().map(|plugin| plugin.id).collect();
    api.db(move |store| store.write(|tx| S::Video::keep_only(tx, &kept)))
        .await?;
    for plugin in installed(api, None).await? {
        one(api, &plugin).await?;
        measure::plugin(api, &plugin).await?;
    }
    Ok(())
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

async fn one<S: Services>(api: &Arc<Api<S>>, plugin: &PluginVideo) -> Result<(), Stop> {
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
    let gathered = tokio::time::timeout(AT_MOST, S::Video::gather(plugin.source.as_ref(), &known)).await;
    let changes = match gathered {
        Ok(Ok(changes)) => changes,
        Ok(Err(failure)) => {
            tracing::warn!(plugin = plugin.id, %failure, "a video plugin could not say what it has");
            return Ok(());
        }
        Err(_) => {
            tracing::warn!(plugin = plugin.id, "a video plugin took too long to say what it has");
            return Ok(());
        }
    };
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
