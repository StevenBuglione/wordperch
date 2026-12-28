use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{AdminVideo, AdminVideoSection, AdminVideoSource, VideoReaders};
use wordperch_store::now;
use wordperch_video_api::Access as _;

use super::{installed, invalid, not_found};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, sent_from_here};
use crate::api::plugins;
use crate::api::support::language;

const MOST_READERS: usize = 1000;

pub(super) async fn sources<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let mut sources = Vec::new();
    for found in installed(api, None).await? {
        let id = found.id.clone();
        let (readers, sections) = api
            .db(move |store| store.read(|db| Ok((S::Video::viewers(db, &id)?, S::Video::admitted(db, &id)?))))
            .await?;
        let sections = sections.into_iter().map(|one| AdminVideoSection {
            id: one.section.id,
            name: one.section.name,
            readers: one.readers,
        });
        sources.push(AdminVideoSource {
            folders: plugins::folders(api, &found.id, language(parts)).await?,
            id: found.id,
            name: found.name,
            readers,
            sections: sections.collect(),
        });
    }
    Ok(ok(&AdminVideo { sources }))
}

pub(super) async fn readers<S: Services>(api: &Arc<Api<S>>, call: &mut Call, source: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let asked: VideoReaders = call.json(65_536, "invalid_screen_request").await?;
    if asked.readers.len() > MOST_READERS {
        return Err(invalid());
    }
    if installed(api, None).await?.iter().all(|found| found.id != source) {
        return Err(not_found());
    }
    let known = api
        .db(move |store| {
            store.write(|tx| match &asked.section {
                Some(section) => S::Video::admit(tx, &source, section, &asked.readers, now()),
                None => S::Video::allow(tx, &source, &asked.readers, now()).map(|()| true),
            })
        })
        .await?;
    if !known {
        return Err(not_found());
    }
    sources(api, &call.parts).await
}
