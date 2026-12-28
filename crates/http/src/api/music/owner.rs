use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{AdminMusic, AdminMusicSource, MusicReaders};
use wordperch_core::language::Language;
use wordperch_music_api::Access as _;
use wordperch_store::now;

use super::player::Player;
use super::{installed, no_source};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, sent_from_here};
use crate::api::plugins;
use crate::api::support::language;

const MOST_READERS: usize = 1000;

async fn shown<S: Services>(api: &Arc<Api<S>>, language: Language) -> Result<Response, Stop> {
    let found = installed(api, None).await?;
    let ids: Vec<String> = found.iter().map(|found| found.id.clone()).collect();
    let listeners = api
        .db(move |store| {
            store.read(|db| {
                let listeners = ids.iter().map(|id| S::Music::listeners(db, id));
                listeners.collect::<wordperch_store::Result<Vec<_>>>()
            })
        })
        .await?;
    let mut sources = Vec::new();
    for (found, readers) in found.into_iter().zip(listeners) {
        sources.push(AdminMusicSource {
            folders: plugins::folders(api, &found.id, language).await?,
            id: found.id,
            name: found.name,
            readers,
        });
    }
    Ok(ok(&AdminMusic { sources }))
}

pub(in crate::api) async fn chosen_folders<S: Services>(api: &Arc<Api<S>>) -> Result<Option<i64>, Stop> {
    let mut chosen = None;
    for found in installed(api, None).await? {
        let folders = plugins::folders(api, &found.id, Language::default())
            .await?
            .map_or(0, |found| found.folders.len());
        chosen = Some(chosen.unwrap_or(0) + i64::try_from(folders).unwrap_or(i64::MAX));
    }
    Ok(chosen)
}

pub(super) async fn overview<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    shown(api, language(parts)).await
}

async fn silence<S: Services>(api: &Arc<Api<S>>, reader: &str, source: &str) -> Result<(), Stop> {
    let found = installed(api, Some(reader)).await?;
    let Some(found) = found.into_iter().find(|found| found.id == source) else {
        return Ok(());
    };
    let found = &found;
    let player = Player { api, reader, found };
    if let Some(place) = player.place().await?
        && let Err(failure) = player.hush(Some(&place)).await
    {
        tracing::warn!(
            source,
            code = failure.code(),
            "a reader's music could not be paused when their access ended"
        );
    }
    Ok(())
}

pub(super) async fn readers<S: Services>(api: &Arc<Api<S>>, call: &mut Call, source: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let asked: MusicReaders = call.json(65_536, "invalid_music_request").await?;
    if asked.readers.len() > MOST_READERS {
        return Err(super::shelf::invalid());
    }
    if installed(api, None).await?.iter().all(|found| found.id != source) {
        return Err(no_source());
    }
    let id = source.clone();
    let before = api
        .db(move |store| store.read(|db| S::Music::listeners(db, &id)))
        .await?;
    for reader in before.iter().filter(|reader| !asked.readers.contains(reader)) {
        silence(api, reader, &source).await?;
    }
    api.db(move |store| store.write(|tx| S::Music::allow(tx, &source, &asked.readers, now())))
        .await?;
    api.music.access.send_replace(());
    shown(api, language(&call.parts)).await
}
