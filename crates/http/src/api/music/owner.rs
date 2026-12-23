use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse as _, Response};
use wordperch_contract::types::{AdminMusic, AdminMusicSource, MusicFolder, MusicFolderChoice, MusicReaders};
use wordperch_music_api::{Access as _, Folder, Folders as _};
use wordperch_store::{Error, now};

use super::player::Player;
use super::{installed, no_source};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, owner_session, trusted, untrusted};

const MOST_READERS: usize = 1000;

fn folder(folder: Folder) -> MusicFolder {
    MusicFolder {
        id: folder.id,
        directory: folder.directory,
        tracks: folder.tracks,
        playlists: folder.playlists,
        unplayable: folder.unplayable,
        waiting: folder.waiting,
        skipped: folder.skipped,
        scanned_at: folder.scanned_at,
        failure: folder.failure,
    }
}

async fn shown<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    let found = installed(api, None).await?;
    let ids: Vec<String> = found.iter().map(|found| found.id.clone()).collect();
    let root = api.config.music.clone();
    let (overview, listeners) = api
        .db(move |store| {
            store.read(|db| {
                let listeners = ids.iter().map(|id| S::Music::listeners(db, id));
                let listeners = listeners.collect::<wordperch_store::Result<Vec<_>>>()?;
                Ok::<_, Error>((S::Music::overview(db, &root)?, listeners))
            })
        })
        .await?;
    let sources = found
        .into_iter()
        .zip(listeners)
        .map(|(found, readers)| AdminMusicSource {
            id: found.id,
            name: found.name,
            readers,
        });
    Ok(ok(&AdminMusic {
        reachable: overview.reachable,
        folders: overview.folders.into_iter().map(folder).collect(),
        available: overview.available,
        sources: sources.collect(),
    }))
}

pub(super) async fn overview<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner_session(api, parts).await?;
    shown(api).await
}

async fn changing<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<(), Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    owner_session(api, parts).await
}

pub(super) async fn add<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    changing(api, &call.parts).await?;
    let choice: MusicFolderChoice = call.json(4096, "invalid_music_request").await?;
    let root = api.config.music.clone();
    api.db(move |store| store.write(|tx| S::Music::choose(tx, &root, &choice.directory, now())))
        .await?;
    api.music.look.notify_one();
    shown(api).await
}

pub(super) async fn remove<S: Services>(api: &Arc<Api<S>>, parts: &Parts, folder: String) -> Result<Response, Stop> {
    changing(api, parts).await?;
    let removed = api.db(move |store| store.write(|tx| S::Music::remove(tx, &folder)));
    if !removed.await? {
        return Err(Stop::Fail(Error::Failure("music_folder_not_found")));
    }
    shown(api).await
}

pub(super) async fn scan<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    changing(api, parts).await?;
    api.music.look.notify_one();
    Ok(StatusCode::ACCEPTED.into_response())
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
    changing(api, &call.parts).await?;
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
    shown(api).await
}
