use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use wordperch_contract::types as t;
use wordperch_library_api::catalog::query::{QueryCalls as _, View, resolve};
use wordperch_library_api::works::Works as _;
use wordperch_store::{Error, now};
use wordperch_video_api::{
    Film, IDENTIFIERS, Identifier, Identity, Kind, LONGEST_TITLE, Links as _, Named, Relation, Saved, Subject, Wanted,
};

use super::{invalid, required};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, sent_from_here};
use crate::api::book;
use crate::api::browse::view;
use crate::api::catalog::Reader;
use crate::api::reading::signed_in;
use crate::api::support::query as param;

const LARGEST: usize = 16 << 10;
const MOST_FILMS: u32 = 50;

pub(super) struct Subjects {
    pub(super) book: String,
    pub(super) series: Option<Subject>,
}

impl Subjects {
    pub(super) fn all(self) -> Vec<Subject> {
        [Subject::Book(self.book)].into_iter().chain(self.series).collect()
    }
}

pub(super) fn subjects<S: Services>(
    db: &Connection,
    view: &View,
    connection: &str,
    book: &str,
) -> wordperch_store::Result<Subjects> {
    let series = S::LibraryCatalogQuery::series_of(view, db, connection, &[book.to_owned()])?;
    let series = series.into_iter().next().and_then(|(_, id)| {
        let (connection, series) = resolve(connection, &id)?;
        let series = series.to_owned();
        Some(Subject::Series { connection, series })
    });
    Ok(Subjects {
        book: S::LibraryWorks::canonical(db, book)?,
        series,
    })
}

struct About {
    reader: Reader,
    view: View,
    book: String,
    series: String,
}

async fn about<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<About, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    let series = book::any_copy(api, &reader, &book).await?.series.name;
    let (_, view, _) = view(api, &reader).await?;
    Ok(About {
        reader,
        view,
        book,
        series,
    })
}

const fn kind(kind: Kind) -> t::ScreenKind {
    match kind {
        Kind::Series => t::ScreenKind::Series,
        Kind::Film | Kind::Season | Kind::Episode | Kind::Collection | Kind::Clip => t::ScreenKind::Film,
    }
}

pub(super) const fn relation(relation: Relation) -> t::ScreenRelation {
    match relation {
        Relation::Adaptation => t::ScreenRelation::Adaptation,
        Relation::LooselyBased => t::ScreenRelation::LooselyBased,
        Relation::Novelisation => t::ScreenRelation::Novelisation,
        Relation::About => t::ScreenRelation::About,
    }
}

const fn related(relation: t::ScreenRelation) -> Relation {
    match relation {
        t::ScreenRelation::Adaptation => Relation::Adaptation,
        t::ScreenRelation::LooselyBased => Relation::LooselyBased,
        t::ScreenRelation::Novelisation => Relation::Novelisation,
        t::ScreenRelation::About => Relation::About,
    }
}

fn identifier(found: Identifier) -> Option<t::ScreenIdentifier> {
    let kind = match found.kind.as_str() {
        "imdb" => t::ScreenIdentifierKind::Imdb,
        "tmdb" => t::ScreenIdentifierKind::Tmdb,
        "tvdb" => t::ScreenIdentifierKind::Tvdb,
        "wikidata" => t::ScreenIdentifierKind::Wikidata,
        _ => return None,
    };
    let value = found.value;
    Some(t::ScreenIdentifier { kind, value })
}

fn film(found: Film) -> t::ScreenFilm {
    t::ScreenFilm {
        id: found.id,
        kind: kind(found.identity.kind),
        title: found.identity.title,
        year: found.identity.year.map(i64::from),
        identifiers: found.identity.identifiers.into_iter().filter_map(identifier).collect(),
        copies: found.copies.into(),
        trailers: found.trailers.into(),
    }
}

async fn answer<S: Services>(api: &Arc<Api<S>>, about: About) -> Result<Response, Stop> {
    let About {
        reader,
        view,
        book,
        series,
    } = about;
    let (links, in_series) = api
        .db(move |store| {
            store.read(|db| {
                let subjects = subjects::<S>(db, &view, &reader.connection, &book)?;
                let in_series = subjects.series.is_some();
                Ok((S::Video::of(db, &subjects.all())?, in_series))
            })
        })
        .await?;
    let links = links.into_iter().map(|link| t::ScreenLink {
        id: link.id,
        about: match link.subject {
            Subject::Book(_) => t::ScreenLinkAbout::Book,
            Subject::Series { .. } => t::ScreenLinkAbout::Series,
        },
        relation: relation(link.relation),
        film: film(link.film),
        suggestions: link.suggested.into_iter().map(film).collect(),
    });
    Ok(ok(&t::ScreenLinks {
        links: links.collect(),
        series: Some(series).filter(|name| in_series && !name.trim().is_empty()),
    }))
}

pub(super) async fn shown<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let book = required(parts, "book")?;
    api.screen.look.notify_one();
    let about = about(api, parts, book).await?;
    answer(api, about).await
}

fn value(kind: &str, value: &str) -> Option<String> {
    let value = value.trim();
    let digits = |text: &str| !text.is_empty() && text.len() <= 12 && text.bytes().all(|byte| byte.is_ascii_digit());
    let known = match kind {
        "imdb" => value.strip_prefix("tt").is_some_and(digits),
        "wikidata" => value.strip_prefix('Q').is_some_and(digits),
        _ => digits(value),
    };
    known.then(|| value.to_owned())
}

fn typed(named: &t::ScreenFilmNamed) -> Option<Identity> {
    let title = named.title.trim();
    if title.is_empty() || title.len() > LONGEST_TITLE || named.identifiers.len() > IDENTIFIERS.len() {
        return None;
    }
    let year = match named.year {
        None => None,
        Some(year) => Some(u16::try_from(year).ok().filter(|year| (1800..=9999).contains(year))?),
    };
    let identifiers = named.identifiers.iter().map(|one| {
        let kind = match one.kind {
            t::ScreenIdentifierKind::Imdb => "imdb",
            t::ScreenIdentifierKind::Tmdb => "tmdb",
            t::ScreenIdentifierKind::Tvdb => "tvdb",
            t::ScreenIdentifierKind::Wikidata => "wikidata",
        };
        Some(Identifier {
            kind: kind.to_owned(),
            value: value(kind, &one.value)?,
        })
    });
    Some(Identity {
        kind: match named.kind {
            t::ScreenKind::Film => Kind::Film,
            t::ScreenKind::Series => Kind::Series,
        },
        title: title.to_owned(),
        year,
        identifiers: identifiers.collect::<Option<_>>()?,
    })
}

fn wanted(change: t::ScreenLinkChange) -> Result<Wanted, Stop> {
    let film = match (change.film, change.named) {
        (Some(film), None) => Named::Known(film),
        (None, Some(named)) => Named::Typed(typed(&named).ok_or_else(invalid)?),
        _ => return Err(invalid()),
    };
    Ok(Wanted {
        film,
        relation: related(change.relation),
    })
}

fn kept(saved: &Saved) -> wordperch_store::Result<()> {
    Err(Error::Failure(match saved {
        Saved::Link(_) => return Ok(()),
        Saved::Already => "screen_already_linked",
        Saved::NoSuchFilm => "screen_film_not_found",
        Saved::NoSuchLink => "screen_link_not_found",
    }))
}

pub(super) async fn add<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let asked: t::ScreenLinkNew = call.json(LARGEST, "invalid_screen_request").await?;
    let wanted = wanted(asked.film)?;
    let about = about(api, &call.parts, asked.book).await?;
    let id = wordperch_store::uuid()?;
    let (view, connection) = (about.view.clone(), about.reader.connection.clone());
    let (book, by) = (about.book.clone(), about.reader.grant.id.clone());
    api.db(move |store| {
        store.write(|tx| {
            let subjects = subjects::<S>(tx, &view, &connection, &book)?;
            let subject = match asked.about {
                t::ScreenLinkAbout::Book => Subject::Book(subjects.book),
                t::ScreenLinkAbout::Series => subjects.series.ok_or(Error::Failure("series_not_found"))?,
            };
            kept(&S::Video::add(tx, &id, &subject, &wanted, &by, now())?)
        })
    })
    .await?;
    answer(api, about).await
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, link: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let book = required(&call.parts, "book")?;
    let wanted = wanted(call.json(LARGEST, "invalid_screen_request").await?)?;
    let about = about(api, &call.parts, book).await?;
    let by = about.reader.grant.id.clone();
    api.db(move |store| store.write(|tx| kept(&S::Video::relink(tx, &link, &wanted, &by, now())?)))
        .await?;
    answer(api, about).await
}

pub(super) async fn remove<S: Services>(api: &Arc<Api<S>>, parts: &Parts, link: String) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let about = about(api, parts, required(parts, "book")?).await?;
    let removed = api
        .db(move |store| store.write(|tx| S::Video::remove(tx, &link)))
        .await?;
    if !removed {
        return Err(Stop::Fail(Error::Failure("screen_link_not_found")));
    }
    answer(api, about).await
}

pub(super) async fn films<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let words = param(&parts.uri, "words").unwrap_or_default();
    let words: String = words.trim().chars().take(200).collect();
    let found = api
        .db(move |store| store.read(|db| S::Video::search(db, &words, MOST_FILMS)))
        .await?;
    Ok(ok(&t::ScreenFilms {
        films: found.films.into_iter().map(film).collect(),
        more: found.more,
    }))
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn an_identifier_has_the_shape_its_service_gives_it() {
        assert_eq!(value("imdb", " tt0000001 ").as_deref(), Some("tt0000001"));
        assert_eq!(value("imdb", "0000001"), None);
        assert_eq!(value("wikidata", "Q42").as_deref(), Some("Q42"));
        assert_eq!(value("tmdb", "603").as_deref(), Some("603"));
        assert_eq!(value("tmdb", "603/../1"), None);
        assert_eq!(value("tvdb", ""), None);
    }
}
