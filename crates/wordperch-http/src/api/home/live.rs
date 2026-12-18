//! Home's rows straight from Kavita (Kotlin `Library.home`'s two live branches): before the reader's first
//! catalogue sync finishes, Kavita's newest 48 series with the series the reader has a place in and that page
//! doesn't list in front; and for a search, the first 48 series Kavita's search finds. Either way each series' main
//! writer comes from Kavita's metadata (`writersOf`).

use std::collections::HashMap;
use std::sync::Arc;

use wordperch_library::home::books::{self, Series};
use wordperch_library_protocol::SeriesRef;

use super::super::Api;
use super::super::account::Stop;
use super::super::browse::live_writers;
use super::super::catalog::{Reader, Upstream, library_failed};

/// How many series Home lists (`PageRequest(1, 48)` and the search's `take(48)`).
const LISTED: usize = 48;

/// The series as Home reads a catalogue row.
fn series(row: SeriesRef) -> Series {
    Series {
        id: row.id,
        library_id: row.section,
        name: row.name,
    }
}

/// Home's series from Kavita, newest first or the search's, in the reader's libraries, each with its main writer.
pub(super) async fn rows(
    api: &Arc<Api>,
    reader: &Reader,
    upstream: &Upstream,
    query: &str,
) -> Result<(Vec<Series>, HashMap<String, Option<String>>), Stop> {
    if upstream.libraries.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }
    let theirs = |row: &Series| upstream.libraries.iter().any(|(id, _)| *id == row.library_id);
    let rows = if query.is_empty() {
        newest(api, reader, upstream, &theirs).await?
    } else {
        let found = match upstream.kavita.search(&upstream.key, query).await {
            Ok(found) => found,
            Err(failure) => return Err(library_failed(api, reader, failure.0).await),
        };
        found.into_iter().map(series).filter(theirs).take(LISTED).collect()
    };
    let ids = rows.iter().map(|s| s.id.clone()).collect();
    let writers = live_writers(api, upstream, &reader.connection, ids).await;
    Ok((rows, writers))
}

/// Kavita's newest 48 series, after the series the reader is reading that those don't include, each asked of Kavita
/// on its own, one at a time; one Kavita can't give is left out.
async fn newest(
    api: &Arc<Api>,
    reader: &Reader,
    upstream: &Upstream,
    theirs: &impl Fn(&Series) -> bool,
) -> Result<Vec<Series>, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let reading = api
        .db(move |store| store.read(|db| Ok(books::in_progress(db, &p, &c)?)))
        .await?;
    let page = match upstream.kavita.newest_series(&upstream.key, 1, 48, None).await {
        Ok(page) => page,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    let recent: Vec<Series> = page.rows.into_iter().map(series).filter(theirs).collect();
    let mut rows = Vec::new();
    for id in reading.iter().filter(|id| recent.iter().all(|s| s.id != **id)) {
        if let Ok(found) = upstream.kavita.series(&upstream.key, id).await {
            let row = Series {
                id: found.id,
                library_id: found.library_id,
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
