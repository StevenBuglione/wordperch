use std::sync::Arc;

use serde::Serialize;
use wordperch_reading_api::position;

use super::super::Api;
use super::super::prepare::contents;
use crate::Services;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LibraryPlace {
    name: String,
    href: String,
    offset: i32,
    progress_percent: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter_title: Option<String>,
    read_at: i64,
}

pub(super) async fn library_offer<S: Services>(
    api: &Arc<Api<S>>,
    edition: String,
    offer: position::LibraryOffer,
) -> LibraryPlace {
    let place = contents::Place {
        edition,
        href: offer.href.clone(),
        offset: usize::try_from(offer.offset).unwrap_or(0),
    };
    let named = contents::titles(api, vec![Some(place)]).await;
    LibraryPlace {
        name: offer.library,
        href: offer.href,
        offset: offer.offset,
        progress_percent: offer.percent,
        chapter_title: named.into_iter().next().flatten(),
        read_at: offer.at,
    }
}
