use std::sync::Arc;

use axum::body::to_bytes;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_content::picture::{LARGEST_FILE, portrait};
use wordperch_contract::types::{BookFoundCover, BookFoundCoverKind, BookOwnCover};
use wordperch_folders_api::adding::Audience;
use wordperch_kavita_api::cover::Cover;
use wordperch_library_api::own_covers::{OwnCovers as _, Picture, Seen, Target};
use wordperch_library_api::showcase::Covers as _;
use wordperch_library_api::works::Works as _;
use wordperch_permissions_api::Permission;
use wordperch_store::{Error, now};

use super::Api;
use super::access::{self, Admitted};
use super::account::{Call, Stop, ok, personal, sent_from_here, token};
use super::book::{Own, book_copy};
use super::catalog::reader;
use super::support::error;
use crate::Services;

const DRAWN: &str = "image/jpeg";

pub(super) const fn audience(private: bool) -> Audience {
    if private { Audience::Private } else { Audience::Everyone }
}

fn may<S: Services>(who: Option<&Admitted>, target: &Target, lent: bool) -> bool {
    !lent && who.is_some_and(|who| target.private || who.may::<S>(Permission::EditDetails))
}

pub(super) enum Chosen {
    Drawn,
    Picture(Cover),
}

pub(super) fn chosen<S: Services>(db: &Connection, seen: Seen<'_>) -> wordperch_store::Result<Option<Chosen>> {
    let Some(own) = S::LibraryOwnCovers::shown(db, seen)? else {
        return Ok(None);
    };
    Ok(Some(match S::LibraryOwnCovers::picture(db, &own.copy)? {
        Some(bytes) => Chosen::Picture(Cover {
            content_type: DRAWN,
            bytes,
        }),
        None => Chosen::Drawn,
    }))
}

fn beneath<S: Services>(db: &Connection, place: &Place) -> wordperch_store::Result<BookFoundCover> {
    let found = S::LibraryOwnCovers::beneath(db, &place.copy)?;
    let kind = match &found {
        Some(found) if found.bare => BookFoundCoverKind::None,
        Some(found) if found.added => BookFoundCoverKind::File,
        Some(_) | None => BookFoundCoverKind::Library,
    };
    Ok(BookFoundCover {
        name: found
            .filter(|_| kind == BookFoundCoverKind::Library)
            .map(|found| found.library),
        kind,
    })
}

fn told<S: Services>(
    db: &Connection,
    seen: Seen<'_>,
    who: Option<&Admitted>,
    place: &Place,
) -> wordperch_store::Result<BookOwnCover> {
    let target = S::LibraryOwnCovers::target(db, seen)?;
    let own = S::LibraryOwnCovers::shown(db, seen)?;
    Ok(BookOwnCover {
        you: own
            .as_ref()
            .is_some_and(|own| own.by.as_deref() == Some(seen.principal)),
        drawn: own.as_ref().is_some_and(|own| own.version.is_none()),
        version: own.and_then(|own| own.version),
        editable: may::<S>(who, &target, place.lent),
        found: beneath::<S>(db, place)?,
    })
}

pub(super) async fn of<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    principal: &str,
    book: &str,
    place: Place,
) -> Result<BookOwnCover, Stop> {
    let who = access::of(parts).ok().cloned();
    let (principal, book) = (principal.to_owned(), book.to_owned());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let seen = Seen {
                    principal: &principal,
                    book: &book,
                    copy: &place.copy,
                };
                told::<S>(db, seen, who.as_ref(), &place)
            })
        })
        .await?)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Place {
    pub(super) copy: String,
    pub(super) lent: bool,
}

impl Place {
    pub(super) fn of<K>(own: &Own<K>, lent: bool) -> Self {
        Self {
            copy: own.copy.clone(),
            lent,
        }
    }
}

pub(super) async fn place<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: &str) -> Result<(String, Place), Stop> {
    let token = token(api, parts, false).await?;
    let reader = reader(api, token, false).await?;
    let (own, loan) = book_copy(api, &reader, book).await?;
    Ok((reader.grant.id, Place::of(&own, loan.is_some())))
}

enum Wanted {
    Found,
    Drawn,
    Picture { version: String, bytes: Vec<u8> },
}

async fn change<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    place: Place,
    wanted: Wanted,
) -> Result<Response, Stop> {
    let who = access::of(parts)?.clone();
    let (assets, state) = (api.config.assets.clone(), Arc::clone(api));
    let (told, reader, private) = personal(api, parts, false, true, move |db, grant, _| {
        let seen = Seen {
            principal: &grant.id,
            book: &book,
            copy: &place.copy,
        };
        let target = S::LibraryOwnCovers::target(db, seen)?;
        if !may::<S>(Some(&who), &target, place.lent) {
            return Err(Error::Failure("permission_denied"));
        }
        let choose = |picture| S::LibraryOwnCovers::choose(db, &target, picture, &grant.id, now());
        match &wanted {
            Wanted::Picture { version, bytes } => choose(Some(Picture { version, bytes }))?,
            Wanted::Drawn => {
                S::LibraryOwnCovers::take_back(db, &target)?;
                let bare = beneath::<S>(db, &place)?.kind == BookFoundCoverKind::None;
                if !bare || S::LibraryOwnCovers::shown(db, seen)?.is_some() {
                    choose(None)?;
                }
            }
            Wanted::Found => S::LibraryOwnCovers::take_back(db, &target)?,
        }
        let work = S::LibraryWorks::canonical(db, &book)?;
        S::LibraryShowcase::forget(&assets, &book)
            .and_then(|()| state.prepare.sized.forget(&work))
            .map_err(|_| Error::Internal("the cover before could not be taken away"))?;
        let told = told::<S>(db, seen, Some(&who), &place)?;
        Ok((told, grant.id.clone(), target.private))
    })
    .await?;
    api.home.catalog_changed();
    api.tell_the_others(&reader, audience(private));
    Ok(ok(&told))
}

async fn replace<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let kind = call.parts.headers.get(header::CONTENT_TYPE);
    if kind.is_none_or(|kind| kind != "application/octet-stream") {
        return Err(Stop::Reply(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "expected_binary",
        )));
    }
    let (_, place) = place(api, &call.parts, &book).await?;
    let bytes = to_bytes(std::mem::take(&mut call.body), LARGEST_FILE)
        .await
        .map_err(|_| Stop::Reply(error(StatusCode::PAYLOAD_TOO_LARGE, "request_too_large")))?;
    let helper = api
        .prepare
        .helper
        .clone()
        .ok_or(Stop::Fail(Error::Internal("no content helper")))?;
    let drawn = tokio::task::spawn_blocking(move || portrait(&helper, &bytes))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or(Stop::Fail(Error::Internal("a cover could not be drawn")))?
        .ok_or(Stop::Fail(Error::Failure("invalid_cover")))?;
    change(
        api,
        &call.parts,
        book,
        place,
        Wanted::Picture {
            version: drawn.version,
            bytes: drawn.large,
        },
    )
    .await
}

async fn settle<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String, wanted: Wanted) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let (_, place) = place(api, parts, &book).await?;
    change(api, parts, book, place, wanted).await
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Asked {
    Replace,
    Draw,
    TakeBack,
}

pub(super) fn asked(method: &Method, action: &str) -> Option<Asked> {
    match (method, action) {
        (&Method::PUT, "own-cover") => Some(Asked::Replace),
        (&Method::DELETE, "own-cover") => Some(Asked::TakeBack),
        (&Method::PUT, "drawn-cover") => Some(Asked::Draw),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    asked: Asked,
) -> Result<Response, Stop> {
    match asked {
        Asked::Replace => replace(api, call, book).await,
        Asked::Draw => settle(api, &call.parts, book, Wanted::Drawn).await,
        Asked::TakeBack => settle(api, &call.parts, book, Wanted::Found).await,
    }
}
