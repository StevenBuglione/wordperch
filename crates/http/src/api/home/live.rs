use std::collections::HashMap;
use std::sync::Arc;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::home::books::Books as _;

use wordperch_library_api::catalog::query;
use wordperch_library_api::home::books::Series;
use wordperch_library_provider_api::SeriesRef;

use super::super::Api;
use super::super::account::Stop;
use super::super::browse::live_writers;
use super::super::catalog::{Reader, Upstream, library_failed};
use crate::Services;

const LISTED: usize = 48;

fn series(connection: &str, row: SeriesRef) -> Series {
    Series {
        id: row.id,
        library_id: query::section(connection, &row.section),
        name: row.name,
    }
}

pub(super) async fn rows<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
    text: &str,
) -> Result<(Vec<Series>, HashMap<String, Option<String>>), Stop> {
    if upstream.libraries.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }
    let theirs = |row: &Series| upstream.libraries.iter().any(|(id, _)| *id == row.library_id);
    let rows = if text.is_empty() {
        newest(api, reader, upstream, &theirs).await?
    } else {
        let found = match upstream.kavita.search(&upstream.key, text).await {
            Ok(found) => found,
            Err(failure) => return Err(library_failed(api, reader, failure.0).await),
        };
        found
            .into_iter()
            .map(|row| series(&reader.connection, row))
            .filter(theirs)
            .take(LISTED)
            .collect()
    };
    let ids = rows.iter().map(|s| s.id.clone()).collect();
    let writers = live_writers(api, upstream, &reader.connection, ids).await;
    Ok((rows, writers))
}

async fn newest<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    upstream: &Upstream<S::KavitaClient>,
    theirs: &impl Fn(&Series) -> bool,
) -> Result<Vec<Series>, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let reading = api
        .db(move |store| store.read(|db| Ok(S::LibraryHomeBooks::in_progress(db, &p, &c)?)))
        .await?;
    let page = match upstream.kavita.newest_series(&upstream.key, 1, 48, None).await {
        Ok(page) => page,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    let recent: Vec<Series> = page
        .rows
        .into_iter()
        .map(|row| series(&reader.connection, row))
        .filter(theirs)
        .collect();
    let mut rows = Vec::new();
    for id in reading.iter().filter(|id| recent.iter().all(|s| s.id != **id)) {
        if let Ok(found) = upstream.kavita.series(&upstream.key, id).await {
            let row = Series {
                id: found.id,
                library_id: query::section(&reader.connection, &found.library_id),
                name: found.name,
            };
            if theirs(&row) {
                rows.push(row);
            }
        }
    }
    rows.extend(recent);
    Ok(rows)
}
