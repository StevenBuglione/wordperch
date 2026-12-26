use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_content::helper::HelperError;
use wordperch_content::picture::{Sizes, sizes};
use wordperch_folders_api::NATIVE;
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::client::Client as _;
use wordperch_kavita_api::cover::Cover;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::offline::Offline as _;
use wordperch_library_api::own_covers::{OwnCover, OwnCovers as _, Seen};
use wordperch_library_api::works::Works as _;
use wordperch_store::now;
use zeroize::Zeroizing;

use super::super::Api;
use super::super::account::Stop;
use super::super::audiobooks::covers;
use super::super::book::{Own, WHOLE_SERIES, Which, book_copy, closed, hidden};
use super::super::catalog::{Reader, current, library_failed};
use super::super::prepare::covers::whole_cover;
use super::super::prepare::sized::{Note, Size, key};
use super::super::support::{error, query};
use crate::Services;

const CHECKED_AGAIN: i64 = 600;
const TRUSTED: i64 = 86_400;
const DRAWN: &str = "image/jpeg";

pub(super) struct Sized {
    pub(super) tag: String,
    pub(super) cover: Cover,
}

impl Sized {
    fn kept(key: &str, size: Size, bytes: Vec<u8>) -> Option<Self> {
        Some(Self {
            tag: format!("\"{key}-{}\"", size.name()),
            cover: Cover {
                content_type: kind(&bytes)?,
                bytes,
            },
        })
    }

    fn full(key: &str, cover: Cover) -> Self {
        Self {
            tag: format!("\"{key}-full\""),
            cover,
        }
    }

    pub(super) fn reply(self, known: bool) -> Response {
        let mut reply = if known {
            StatusCode::NOT_MODIFIED.into_response()
        } else {
            let mut reply = (StatusCode::OK, Body::from(self.cover.bytes)).into_response();
            reply
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(self.cover.content_type));
            reply
        };
        let headers = reply.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
        headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        if let Ok(tag) = HeaderValue::from_str(&self.tag) {
            headers.insert(header::ETAG, tag);
        }
        reply
    }
}

pub(super) fn kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some(DRAWN),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

pub(super) fn asked(uri: &Uri) -> Result<Option<Size>, Stop> {
    match query(uri, "size").as_deref() {
        None => Ok(None),
        Some("small") => Ok(Some(Size::Small)),
        Some("medium") => Ok(Some(Size::Medium)),
        Some(_) => Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_cover_size",
        ))),
    }
}

pub(super) fn known(headers: &HeaderMap, tag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|one| one.trim().trim_start_matches("W/"))
        .any(|one| one == tag)
}

struct Facts {
    book: String,
    own: Option<OwnCover>,
    edition: Option<String>,
    changed: Option<String>,
}

struct Making<K> {
    asked: String,
    copy: String,
    facts: Facts,
    since: u64,
    kavita: K,
    key: Zeroizing<String>,
    series: String,
    chapter: Option<String>,
    native: bool,
}

impl<K: Clone> Making<K> {
    fn of(asked: &str, own: &Own<K>, facts: Facts, since: u64) -> Self {
        Self {
            asked: asked.to_owned(),
            copy: own.copy.clone(),
            facts,
            since,
            kavita: own.upstream.kavita.clone(),
            key: own.upstream.key.clone(),
            series: own.series.id.clone(),
            chapter: (own.chapter != WHOLE_SERIES).then(|| own.chapter.clone()),
            native: own.upstream.source.connection == NATIVE,
        }
    }
}

pub(super) async fn cover<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    which: Which,
    size: Size,
) -> Result<Sized, Stop> {
    let since = api.prepare.sized.forgotten();
    let (own, loan) = book_copy(api, reader, book).await?;
    let mut facts = facts(api, reader, book, &own).await?;
    let sized = match facts.own.take().filter(|_| which == Which::Shown) {
        Some(OwnCover {
            version: Some(version), ..
        }) => {
            let seen = Seen {
                principal: &reader.grant.id,
                book,
                copy: &own.copy,
            };
            chosen(api, (&facts.book, since), seen, &version, size).await
        }
        Some(OwnCover { version: None, .. }) => Err(hidden()),
        None => match found(api, Making::of(book, &own, facts, since), size).await {
            Ok(sized) => Ok(sized),
            Err(Failure("upstream_not_found")) => Err(hidden()),
            Err(Failure(code)) => Err(library_failed(api, &own.upstream.source, code).await),
        },
    };
    current(api, &own.upstream.source).await?;
    closed(api, reader, loan.as_ref(), sized).await
}

async fn facts<S: Services, K>(api: &Arc<Api<S>>, reader: &Reader, book: &str, own: &Own<K>) -> Result<Facts, Stop> {
    let (principal, book, copy) = (reader.grant.id.clone(), book.to_owned(), own.copy.clone());
    let (connection, series) = (own.upstream.source.connection.clone(), own.series.id.clone());
    let originals = api.prepare.dirs.originals();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let seen = Seen {
                    principal: &principal,
                    book: &book,
                    copy: &copy,
                };
                Ok(Facts {
                    own: S::LibraryOwnCovers::shown(db, seen)?,
                    edition: S::LibraryOffline::copy(db, &book, &originals)?.map(|(_, digest, _)| digest),
                    changed: S::LibraryCatalogStates::series_changed_at(db, &connection, &series)?,
                    book: S::LibraryWorks::canonical(db, &book)?,
                })
            })
        })
        .await?)
}

async fn chosen<S: Services>(
    api: &Arc<Api<S>>,
    (book, since): (&str, u64),
    seen: Seen<'_>,
    version: &str,
    size: Size,
) -> Result<Sized, Stop> {
    let name = key("own", version.as_bytes());
    if let Some(sized) = kept(api, book, &name, size).await {
        return Ok(sized);
    }
    let _alone = api.prepare.sized.alone(&name).await;
    if let Some(sized) = kept(api, book, &name, size).await {
        return Ok(sized);
    }
    let [principal, asked, copy] = [seen.principal, seen.book, seen.copy].map(str::to_owned);
    let (version, bytes) = api
        .db(move |store| {
            store.read(|db| {
                let seen = Seen {
                    principal: &principal,
                    book: &asked,
                    copy: &copy,
                };
                let Some(own) = S::LibraryOwnCovers::shown(db, seen)? else {
                    return Ok(None);
                };
                Ok(own.version.zip(S::LibraryOwnCovers::picture(db, &own.copy)?))
            })
        })
        .await?
        .ok_or_else(hidden)?;
    let cover = Cover {
        content_type: DRAWN,
        bytes,
    };
    Ok(made(api, book, since, key("own", version.as_bytes()), cover, size).await)
}

async fn found<S: Services>(api: &Arc<Api<S>>, making: Making<S::KavitaClient>, size: Size) -> Result<Sized, Failure> {
    if let Some((sized, at)) = noted(api, &making, size).await {
        if now() - at >= CHECKED_AGAIN {
            check_again(api, making, size);
        }
        return Ok(sized);
    }
    let _alone = api.prepare.sized.alone(&making.copy).await;
    if let Some((sized, _)) = noted(api, &making, size).await {
        return Ok(sized);
    }
    fetched(api, &making, size).await
}

fn check_again<S: Services>(api: &Arc<Api<S>>, making: Making<S::KavitaClient>, size: Size) {
    let Some(alone) = api.prepare.sized.alone_now(&making.copy) else {
        return;
    };
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let _alone = alone;
        let Ok(_turn) = api.prepare.sized.refreshing.acquire().await else {
            return;
        };
        if let Err(Failure("upstream_not_found")) = fetched(&api, &making, size).await {
            api.prepare.sized.drop_note(&making.facts.book, &making.copy);
        }
    });
}

async fn noted<S: Services>(api: &Arc<Api<S>>, making: &Making<S::KavitaClient>, size: Size) -> Option<(Sized, i64)> {
    let (state, book, copy) = (Arc::clone(api), making.facts.book.clone(), making.copy.clone());
    let (edition, changed) = (making.facts.edition.clone(), making.facts.changed.clone());
    tokio::task::spawn_blocking(move || {
        let sized = &state.prepare.sized;
        let note = sized.note(&book, &copy)?;
        let stands = note.edition == edition && note.changed == changed && (0..TRUSTED).contains(&(now() - note.at));
        let bytes = stands.then(|| sized.picture(&book, &note.key, size))??;
        Some((Sized::kept(&note.key, size, bytes)?, note.at))
    })
    .await
    .ok()
    .flatten()
}

async fn kept<S: Services>(api: &Arc<Api<S>>, book: &str, key: &str, size: Size) -> Option<Sized> {
    let (state, book, key) = (Arc::clone(api), book.to_owned(), key.to_owned());
    tokio::task::spawn_blocking(move || Sized::kept(&key, size, state.prepare.sized.picture(&book, &key, size)?))
        .await
        .ok()
        .flatten()
}

async fn fetched<S: Services>(
    api: &Arc<Api<S>>,
    making: &Making<S::KavitaClient>,
    size: Size,
) -> Result<Sized, Failure> {
    let Making { facts, copy, .. } = making;
    let recorded = match making.chapter.as_deref() {
        Some(chapter) if making.native => covers::of_copy(api, chapter).await,
        _ => None,
    };
    let cover = if let Some(cover) = recorded {
        cover?
    } else {
        let picture = making
            .kavita
            .cover(&making.key, &making.series, making.chapter.as_deref())
            .await?;
        super::super::cover_checks::served(api, copy.clone(), picture.clone());
        whole_cover(api, &making.asked, picture).await
    };
    let key = key("found", &cover.bytes);
    let sized = match kept(api, &facts.book, &key, size).await {
        Some(sized) => sized,
        None => made(api, &facts.book, making.since, key.clone(), cover, size).await,
    };
    let note = Note {
        key,
        edition: facts.edition.clone(),
        changed: facts.changed.clone(),
        at: now(),
    };
    let (state, book, copy, since) = (Arc::clone(api), facts.book.clone(), copy.clone(), making.since);
    drop(tokio::task::spawn_blocking(move || state.prepare.sized.keep_note(&book, &copy, &note, since)).await);
    Ok(sized)
}

async fn made<S: Services>(api: &Arc<Api<S>>, book: &str, since: u64, key: String, cover: Cover, size: Size) -> Sized {
    let Some(helper) = api.prepare.helper.clone() else {
        return Sized::full(&key, cover);
    };
    let Ok(_turn) = api.prepare.covering.acquire().await else {
        return Sized::full(&key, cover);
    };
    let (state, book, name, bytes) = (Arc::clone(api), book.to_owned(), key.clone(), cover.bytes.clone());
    let drawn = tokio::task::spawn_blocking(move || {
        let sizes = match sizes(&helper, &bytes) {
            Ok(Some(sizes)) => sizes,
            Ok(None) | Err(HelperError::Crashed { .. } | HelperError::TimedOut(_) | HelperError::OutputTooLarge(_)) => {
                Sizes {
                    small: bytes.clone(),
                    medium: bytes,
                }
            }
            Err(error) => {
                tracing::warn!(%error, "A cover could not be made smaller");
                return None;
            }
        };
        state.prepare.sized.keep(&book, &name, &sizes, since);
        let bytes = match size {
            Size::Small => sizes.small,
            Size::Medium => sizes.medium,
        };
        Sized::kept(&name, size, bytes)
    })
    .await;
    drawn.ok().flatten().unwrap_or_else(|| Sized::full(&key, cover))
}
