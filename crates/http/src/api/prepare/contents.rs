use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wordperch_content::contents::{Contents, VERSION};
use wordperch_content::{comic, ebooks, epub, pdf};
use wordperch_intelligence_api::rules::debrief::Part;
use wordperch_library_api::offline::Offline as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::printed::{Printed as _, Stretch};

use super::format::{self, Format, Unread};
use super::pages::{self, Lru};
use super::{files, lock, routes};
use crate::Services;
use crate::api::Api;
use chapters::{Books, Chapters, Known};
use numbers::keep_chapters;

mod beginnings;
mod chapters;
mod numbers;

pub(in crate::api) use beginnings::{Begins, beginnings};

pub(super) use numbers::start;

const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(super) struct Kept {
    read: Mutex<Lru<Arc<Contents>>>,
    gate: tokio::sync::Semaphore,
    waiting: Mutex<HashSet<String>>,
    chapters: Mutex<Books>,
    pictures: Mutex<Lru<Arc<HashSet<String>>>>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            read: Mutex::new(Lru::new(256)),
            gate: tokio::sync::Semaphore::new(2),
            waiting: Mutex::default(),
            chapters: Mutex::default(),
            pictures: Mutex::new(Lru::new(256)),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::api) struct Named {
    pub(in crate::api) title: Option<String>,
    pub(in crate::api) number: Option<i32>,
    pub(in crate::api) words_left: Option<i32>,
    pub(in crate::api) chapters: Option<i32>,
}

impl Named {
    pub(in crate::api) const fn printed(&self) -> bool {
        self.chapters.is_some()
    }

    pub(in crate::api) fn of(printed: Vec<Stretch>, place: &Place) -> Option<Self> {
        Some(Self::within(&Chapters::of(printed)?, &place.spot()))
    }

    fn within(chapters: &Chapters, place: &Spot<'_>) -> Self {
        let offset = i32::try_from(place.offset).unwrap_or(i32::MAX);
        let here = chapters.at(place.href, offset);
        let (number, words_left) = here
            .as_ref()
            .map_or((None, None), |here| (here.number, Some(here.words_left)));
        Self {
            title: here.and_then(|here| here.title),
            number,
            words_left,
            chapters: Some(chapters.count),
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::api) struct Place {
    pub(in crate::api) edition: String,
    pub(in crate::api) href: String,
    pub(in crate::api) offset: usize,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::api) struct Spot<'a> {
    pub(in crate::api) edition: &'a str,
    pub(in crate::api) href: &'a str,
    pub(in crate::api) offset: usize,
}

impl From<Spot<'_>> for Place {
    fn from(spot: Spot<'_>) -> Self {
        Self {
            edition: spot.edition.to_owned(),
            href: spot.href.to_owned(),
            offset: spot.offset,
        }
    }
}

impl Place {
    fn spot(&self) -> Spot<'_> {
        Spot {
            edition: &self.edition,
            href: &self.href,
            offset: self.offset,
        }
    }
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
    Ok(source.and_then(|(digest, version)| with_contents::<S>(digest, &version)))
}

fn with_contents<S: Services>(digest: String, version: &str) -> Option<String> {
    let may = version != pdf::PDFBOX_TEXT_VERSION && S::LibraryOffline::is_digest(&digest);
    may.then_some(digest)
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

fn spots(places: &[Option<Place>]) -> Vec<Option<Spot<'_>>> {
    places.iter().map(|place| place.as_ref().map(Place::spot)).collect()
}

fn name_each(
    places: &[Option<Spot<'_>>],
    known: &[Option<Arc<Known>>],
    mut contents: impl FnMut(&str) -> Option<Arc<Contents>>,
) -> Vec<Named> {
    let mut name = |(place, known): (&Option<Spot<'_>>, &Option<Arc<Known>>)| {
        let (place, known) = (place.as_ref()?, known.as_ref()?);
        if let Some(chapters) = &known.chapters {
            return Some(Named::within(chapters, place));
        }
        let digest = known.digest.as_deref().filter(|_| !place.href.is_empty())?;
        Some(Named {
            title: Some(contents(digest)?.at(place.href, place.offset)?.title.clone()),
            ..Named::default()
        })
    };
    places
        .iter()
        .zip(known)
        .map(|each| name(each).unwrap_or_default())
        .collect()
}

pub(in crate::api) fn from_memory<S: Services>(api: &Api<S>, places: &[Option<Spot<'_>>]) -> Option<Vec<Named>> {
    let (books, _) = chapters::remembered(api, places);
    if places
        .iter()
        .zip(&books)
        .any(|(place, book)| place.is_some() && book.is_none())
    {
        return None;
    }
    let mut complete = true;
    let named = name_each(places, &books, |digest| {
        let found = lock(&api.prepare.contents.read).get(digest);
        complete &= found.is_some();
        found
    });
    complete.then_some(named)
}

fn look_up<S: Services>(
    api: &Api<S>,
    db: &rusqlite::Connection,
    places: &[Option<Place>],
) -> wordperch_store::Result<(Vec<Named>, Vec<String>)> {
    let books = chapters::look_up(api, db, places)?;
    let mut missing: Vec<String> = Vec::new();
    let named = name_each(&spots(places), &books, |digest| {
        if missing.iter().any(|one| one == digest) {
            return None;
        }
        let found = known(api, digest);
        if found.is_none() {
            missing.push(digest.to_owned());
        }
        found
    });
    Ok((named, missing))
}

pub(in crate::api) async fn named<S: Services>(api: &Arc<Api<S>>, places: Vec<Option<Place>>) -> Vec<Named> {
    if let Some(named) = from_memory(api, &spots(&places)) {
        return named;
    }
    let unnamed = vec![Named::default(); places.len()];
    let state = Arc::clone(api);
    let found = api.db(move |store| store.read(|db| look_up(&state, db, &places))).await;
    let Ok((named, mut missing)) = found else {
        return unnamed;
    };
    missing.retain(|digest| files::is_file(&api.prepare.dirs.original::<S>(digest)));
    read_later(api, missing);
    named
}

pub(in crate::api) async fn printed<S: Services>(api: &Arc<Api<S>>, edition: &str) -> Vec<Stretch> {
    let asked = edition.to_owned();
    let read = api.db(move |store| {
        store.read(|db| {
            let found = S::ReadingPrinted::stretches(db, std::slice::from_ref(&asked))?;
            Ok(found.into_values().next().unwrap_or_default())
        })
    });
    read.await.unwrap_or_default()
}

pub(in crate::api) async fn chapter_around<S: Services>(
    api: &Arc<Api<S>>,
    edition: &str,
    href: &str,
    at: i32,
) -> Option<(Option<i32>, Vec<Part>)> {
    Chapters::of(printed(api, edition).await)?.around(href, at)
}

pub(in crate::api) async fn titles<S: Services>(api: &Arc<Api<S>>, places: Vec<Option<Place>>) -> Vec<Option<String>> {
    named(api, places).await.into_iter().map(|named| named.title).collect()
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
