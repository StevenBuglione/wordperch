use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_audiobooks_api::{Asked, Audiobooks as _, NewMusic};
use wordperch_contract::types::{
    BookMusic, BookMusicChange, BookMusicSet, ChapterMusic, MusicChapterChange, MusicChoice, MusicChoiceKind,
    MusicFollowed,
};
use wordperch_music_api::{Command, Kind as ItemKind, LONGEST_ID};
use wordperch_reading_api::music::{BookMusic as _, Choice, Chosen, Kind, Part};
use wordperch_store::{Error, now};

use super::player::Player;
use super::{Found, everyone, one, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, trusted, untrusted};
use crate::api::audiobooks::{asking, libraries, no_audiobook};
use crate::api::book::{checked_edition, in_edition, with_book};
use crate::api::catalog::Reader;
use crate::api::reading::{param, signed_in};

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_music_choice"))
}

fn shown(choice: Choice, sources: &[Found]) -> MusicChoice {
    let kept = |text: String| (!text.is_empty()).then_some(text);
    MusicChoice {
        available: choice.kind == Kind::None || sources.iter().any(|found| found.id == choice.source),
        kind: match choice.kind {
            Kind::Album => MusicChoiceKind::Album,
            Kind::Playlist => MusicChoiceKind::Playlist,
            Kind::Track => MusicChoiceKind::Track,
            Kind::None => MusicChoiceKind::None,
        },
        source: kept(choice.source),
        item: kept(choice.item),
        title: kept(choice.title),
    }
}

async fn recorded<S: Services>(api: &Arc<Api<S>>, id: &str) -> Result<bool, Stop> {
    let id = id.to_owned();
    Ok(api
        .db(move |store| store.read(|db| Ok(S::Audiobooks::is_one(db, &id)?)))
        .await?)
}

async fn kept<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: String,
    edition: Option<String>,
) -> Result<Chosen, Stop> {
    if recorded(api, &book).await? {
        let found = asking(api, reader, move |db, asked| S::Audiobooks::music(db, asked, &book)).await?;
        return found.ok_or_else(no_audiobook);
    }
    in_edition(api, reader, move |db, user, _| {
        S::ReadingMusic::chosen(db, user, &book, edition.as_deref())
    })
    .await
}

async fn answer<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    chosen: Chosen,
) -> Result<Response, Stop> {
    let sources = everyone(api, &reader.grant.id).await?;
    let chapters = chosen.chapters.into_iter().map(|(href, choice)| ChapterMusic {
        href,
        music: shown(choice, &sources),
    });
    Ok(ok(&BookMusic {
        on: chosen.on,
        chapters: chapters.collect(),
        book: chosen.book.map(|choice| shown(choice, &sources)),
    }))
}

pub(super) async fn chosen<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let chosen = kept(api, &reader, book, param(parts, "edition")).await?;
    answer(api, &reader, chosen).await
}

async fn picked<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    change: &BookMusicChange,
) -> Result<Option<Option<Choice>>, Stop> {
    let Some(set) = change.set else {
        return Ok(None);
    };
    let asked = (change.source.as_deref(), change.item.as_deref());
    match (set, asked) {
        (BookMusicSet::None, (None, None)) => Ok(Some(Some(Choice::silence()))),
        (BookMusicSet::Nothing, (None, None)) => Ok(Some(None)),
        (BookMusicSet::Music, (Some(source), Some(item))) if (1..=LONGEST_ID).contains(&item.len()) => {
            let found = one(api, reader, source).await?;
            let item = found.source.find(item).await.map_err(|failure| refused(&failure))?;
            Ok(Some(Some(Choice {
                kind: match item.kind {
                    ItemKind::Album => Kind::Album,
                    ItemKind::Playlist => Kind::Playlist,
                    ItemKind::Track => Kind::Track,
                },
                source: found.id,
                item: item.id,
                title: item.title,
            })))
        }
        _ => Err(invalid()),
    }
}

async fn under_a_recording<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: String,
    change: BookMusicChange,
) -> Result<Chosen, Stop> {
    let open = asking(api, reader, {
        let id = id.clone();
        move |db, asked| S::Audiobooks::music(db, asked, &id)
    });
    open.await?.ok_or_else(no_audiobook)?;
    let picked = picked(api, &reader.grant.id, &change).await?;
    let reader = reader.clone();
    let chosen = api.db(move |store| {
        store.write(|tx| {
            let libraries = libraries::<S>(tx, &reader)?;
            let asked = Asked {
                reader: &reader.grant.id,
                libraries: &libraries,
            };
            let new = NewMusic {
                choice: picked.as_ref().map(Option::as_ref),
                chapters: change.chapters.as_deref(),
                on: change.on,
            };
            S::Audiobooks::choose_music(tx, asked, &id, new, now())
        })
    });
    chosen.await?.ok_or_else(no_audiobook)
}

pub(super) async fn set<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: BookMusicChange = call.json(1024 * 1024, "invalid_music_choice").await?;
    let reader = signed_in(api, &call.parts, display, true).await?;
    if change.chapters.is_some() && (change.edition.is_none() || change.set.is_none()) {
        return Err(invalid());
    }
    if recorded(api, &book).await? {
        let chosen = under_a_recording(api, &reader, book, change).await?;
        return answer(api, &reader, chosen).await;
    }
    with_book(api, &reader, &book).await?;
    let picked = picked(api, &reader.grant.id, &change).await?;
    let (work, edition) = (book.clone(), change.edition.clone());
    in_edition(api, &reader, move |db, user, _| {
        if let Some(choice) = picked {
            let part = match (&change.edition, &change.chapters) {
                (Some(edition), Some(hrefs)) => Part::Chapters { edition, hrefs },
                _ => Part::Book,
            };
            S::ReadingMusic::choose(db, user, &work, part, choice.as_ref(), now())?;
        }
        if let Some(on) = change.on {
            S::ReadingMusic::switch(db, user, &work, on, now())?;
        }
        Ok(())
    })
    .await?;
    let chosen = kept(api, &reader, book, edition).await?;
    answer(api, &reader, chosen).await
}

fn wanted(choice: Option<&Choice>) -> Option<&Choice> {
    choice.filter(|choice| choice.kind != Kind::None)
}

async fn moved<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    before: Option<&Choice>,
    after: Option<&Choice>,
) -> Result<bool, Stop> {
    if let Some(before) = wanted(before)
        && let Ok(found) = one(api, reader, &before.source).await
    {
        let found = &found;
        let player = Player { api, reader, found };
        if player.plays_elsewhere().await? {
            if !player.now().await?.playing {
                return Ok(false);
            }
            if wanted(after).is_none_or(|after| after.source != before.source) {
                player.tell(&Command::Pause).await?;
            }
        }
    }
    let Some(after) = wanted(after) else {
        return Ok(false);
    };
    let found = &one(api, reader, &after.source).await?;
    let player = Player { api, reader, found };
    if !player.plays_elsewhere().await? {
        return Ok(false);
    }
    if player.place().await?.is_some_and(|place| place.lost) {
        return Err(refused(&wordperch_music_api::Failure::DestinationGone));
    }
    player.tell(&Command::Play(after.item.clone())).await?;
    Ok(true)
}

fn same(a: Option<&Choice>, b: Option<&Choice>) -> bool {
    match (wanted(a), wanted(b)) {
        (Some(a), Some(b)) => a.source == b.source && a.item == b.item,
        (a, b) => a.is_none() && b.is_none(),
    }
}

pub(super) async fn follow<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: MusicChapterChange = call.json(16_384, "invalid_music_request").await?;
    let reader = signed_in(api, &call.parts, display, true).await?;
    if !recorded(api, &book).await? {
        checked_edition(api, &reader, &change.edition, false).await?;
    }
    let chosen = kept(api, &reader, book, Some(change.edition)).await?;
    let chosen = if chosen.on { chosen } else { Chosen::default() };
    let (before, after) = (chosen.at(&change.from), chosen.at(&change.to));
    let changed = !same(before, after);
    let who = &reader.grant.id;
    let started = changed && moved(api, who, before, after).await?;
    let sources = everyone(api, who).await?;
    Ok(ok(&MusicFollowed {
        music: after.cloned().map(|choice| shown(choice, &sources)),
        changed,
        started,
    }))
}
