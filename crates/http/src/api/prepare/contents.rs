use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wordperch_content::contents::{Contents, VERSION};
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_library_api::offline::Offline as _;
use wordperch_reading_api::edition::Edition as _;

use super::format::{self, Format, Unread};
use super::pages::{self, Lru};
use super::{files, lock, routes};
use crate::Services;
use crate::api::Api;
use numbers::keep_chapters;

mod numbers;

pub(super) use numbers::start;

const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(super) struct Kept {
    read: Mutex<Lru<Arc<Contents>>>,
    gate: tokio::sync::Semaphore,
    waiting: Mutex<HashSet<String>>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            read: Mutex::new(Lru::new(256)),
            gate: tokio::sync::Semaphore::new(2),
            waiting: Mutex::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::api) struct Place {
    pub(in crate::api) edition: String,
    pub(in crate::api) href: String,
    pub(in crate::api) offset: usize,
}

fn kept_file<S: Services>(api: &Api<S>, digest: &str) -> PathBuf {
    api.prepare.dirs.pages(digest).join(format!("contents-{VERSION}.json"))
}

fn known<S: Services>(api: &Api<S>, digest: &str) -> Option<Arc<Contents>> {
    if let Some(found) = lock(&api.prepare.contents.read).get(digest) {
        return Some(found);
    }
    let bytes = files::read(&kept_file(api, digest))?;
    let found = Arc::new(serde_json::from_slice::<Contents>(&bytes).ok()?);
    lock(&api.prepare.contents.read).put(digest.to_owned(), Arc::clone(&found));
    Some(found)
}

fn digest_of<S: Services>(db: &rusqlite::Connection, edition: &str) -> wordperch_store::Result<Option<String>> {
    let source = S::ReadingEdition::source(db, edition)?;
    Ok(source
        .filter(|(digest, version)| version != pdf::PDFBOX_TEXT_VERSION && S::LibraryOffline::is_digest(digest))
        .map(|(digest, _)| digest))
}

async fn blocking<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&Api<S>) -> Result<T, Unread> + Send + 'static,
) -> Result<T, Unread> {
    let api = Arc::clone(api);
    tokio::task::spawn_blocking(move || work(&api))
        .await
        .map_err(|e| Unread::Internal(e.to_string()))?
}

async fn from_file<S: Services>(api: &Arc<Api<S>>, digest: &str) -> Result<Contents, Unread> {
    let original = api.prepare.dirs.original::<S>(digest);
    let detected = original.clone();
    let kind = blocking(api, move |_| {
        format::kept(&detected).map_err(|e| Unread::Internal(e.to_string()))
    })
    .await?;
    let paged = matches!(kind, Format::Pdf | Format::Comic(_));
    if paged {
        let places = pages::layout(api, digest).await?.places();
        return blocking(api, move |api| {
            let helper = pages::helper(api)?;
            let marks = if kind == Format::Pdf {
                pdf::marks(helper, &original).map_err(|e| Unread::Internal(e.to_string()))?
            } else {
                comic::marks(helper, &original).map_err(|e| Unread::Internal(e.to_string()))?
            };
            Ok(Contents::paged(&places, marks))
        })
        .await;
    }
    let digest = digest.to_owned();
    blocking(api, move |api| {
        let path = routes::readable(api, &digest, kind)?;
        let read = match kind {
            Format::Ebook(ebooks::Format::Fb2 | ebooks::Format::Fb2Zip) => epub::headings(&path),
            Format::Epub
            | Format::Ebook(ebooks::Format::Kepub)
            | Format::Refused(_)
            | Format::Pdf
            | Format::Comic(_) => epub::contents(&path),
        };
        read.map_err(|e| Unread::Reader(e.code()))
    })
    .await
}

async fn read<S: Services>(api: &Arc<Api<S>>, digest: &str) -> Option<Arc<Contents>> {
    let _permit = api.prepare.contents.gate.acquire().await.ok()?;
    if let Some(found) = known(api, digest) {
        return Some(found);
    }
    if !files::is_file(&api.prepare.dirs.original::<S>(digest)) {
        return None;
    }
    let (found, keep) = match from_file(api, digest).await {
        Ok(found) => (found, true),
        Err(Unread::Reader(_)) => (Contents::default(), true),
        Err(Unread::Internal(why)) => {
            tracing::warn!(%why, "A book's table of contents could not be read");
            (Contents::default(), false)
        }
    };
    let found = Arc::new(found);
    lock(&api.prepare.contents.read).put(digest.to_owned(), Arc::clone(&found));
    if keep && let Ok(json) = serde_json::to_vec(found.as_ref()) {
        let target = kept_file(api, digest);
        drop(tokio::task::spawn_blocking(move || files::write_atomically(&target, &json)).await);
    }
    Some(found)
}

fn read_later<S: Services>(api: &Arc<Api<S>>, digests: Vec<String>) {
    let mut asked = Vec::new();
    {
        let mut waiting = lock(&api.prepare.contents.waiting);
        asked.extend(digests.into_iter().filter(|digest| waiting.insert(digest.clone())));
    }
    if asked.is_empty() {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        for digest in asked {
            read(&api, &digest).await;
            lock(&api.prepare.contents.waiting).remove(&digest);
        }
    });
}

async fn read_and_keep<S: Services>(api: Arc<Api<S>>, edition: String) -> Option<Arc<Contents>> {
    let digest = {
        let edition = edition.clone();
        api.db(move |store| store.read(|db| digest_of::<S>(db, &edition)))
            .await
            .ok()??
    };
    let found = match known(&api, &digest) {
        Some(found) => found,
        None => read(&api, &digest).await?,
    };
    keep_chapters(&api, edition, &found).await;
    Some(found)
}

pub(in crate::api) async fn of_edition<S: Services>(api: &Arc<Api<S>>, edition: &str) -> Option<Arc<Contents>> {
    let reading = tokio::spawn(read_and_keep(Arc::clone(api), edition.to_owned()));
    tokio::time::timeout(PATIENCE, reading).await.ok()?.ok()?
}

fn look_up<S: Services>(
    api: &Api<S>,
    db: &rusqlite::Connection,
    places: &[Option<Place>],
) -> wordperch_store::Result<(Vec<Option<String>>, Vec<String>)> {
    let mut books: HashMap<&str, Option<Arc<Contents>>> = HashMap::new();
    let mut missing = Vec::new();
    for place in places.iter().flatten() {
        if books.contains_key(place.edition.as_str()) {
            continue;
        }
        let digest = digest_of::<S>(db, &place.edition)?;
        let read = digest.as_ref().and_then(|digest| known(api, digest));
        if read.is_none() {
            missing.extend(digest);
        }
        books.insert(&place.edition, read);
    }
    let title = |place: &Place| {
        let contents = books.get(place.edition.as_str())?.as_ref()?;
        Some(contents.at(&place.href, place.offset)?.title.clone())
    };
    let titles = places.iter().map(|place| title(place.as_ref()?)).collect();
    Ok((titles, missing))
}

pub(in crate::api) async fn titles<S: Services>(api: &Arc<Api<S>>, places: Vec<Option<Place>>) -> Vec<Option<String>> {
    let unnamed = vec![None; places.len()];
    if places.iter().all(Option::is_none) {
        return unnamed;
    }
    let state = Arc::clone(api);
    let found = api.db(move |store| store.read(|db| look_up(&state, db, &places))).await;
    let Ok((titles, mut missing)) = found else {
        return unnamed;
    };
    missing.retain(|digest| files::is_file(&api.prepare.dirs.original::<S>(digest)));
    read_later(api, missing);
    titles
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
