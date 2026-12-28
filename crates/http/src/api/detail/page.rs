use wordperch_library_api::notebook::Notebook as _;
use wordperch_study_api::notes::Notes as _;
mod about;
mod gone;
mod notes;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::{
    catalog::query::QueryCalls as _, catalog::states::States as _, loans::Loans as _, notes::Notes as _,
};
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_study_api::enrichments::Enrichments as _;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use wordperch_content::contents::Entry;
use wordperch_core::language::Language;
use wordperch_core::numeric::Wrap as _;
use wordperch_library_api::catalog::query::{Book, Query, View};
use wordperch_library_api::catalog::states;
use wordperch_library_api::catalog::states::{Located, Summary};
use wordperch_library_api::cover_checks::CoverChecks as _;
use wordperch_library_api::first_published::FirstPublished as _;
use wordperch_library_api::home::cinema::Writer;
use wordperch_library_api::recordings::{Recording, Recordings as _};
use wordperch_library_api::shelves::JavaDouble;
use wordperch_store::now;

use super::super::Api;
use super::super::account::Stop;
use super::super::annotations::Borrowed;
use super::super::book::{book_copy, closed};
use super::super::browse::{ShelfBook, add_own_facts, book_authors, provider_json, shelf_book};
use super::super::catalog::Reader;
use super::super::own_cover::Place;
use super::super::prepare;
use super::names;
use crate::Services;
pub(in crate::api) use about::About;
pub(super) use gone::gone_page;
use notes::{note_card, study_notes};

const FINISHED_PERCENT: i32 = 99;
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct CinemaBook {
    pub(in crate::api) id: String,
    pub(in crate::api) title: String,
    pub(in crate::api) library: String,
    pub(in crate::api) author: Option<String>,
    pub(in crate::api) edition_id: Option<String>,
    pub(super) section_href: Option<String>,
    #[serde(skip)]
    pub(super) offset: i32,
    pub(in crate::api) progress_percent: i32,
    cover_path: String,
    pub(in crate::api) chapter: Option<i32>,
    pub(in crate::api) chapters: Option<i32>,
    minutes_left: Option<i32>,
    minutes: Option<i32>,
    words_left: Option<i32>,
    words: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) chapter_words_left: Option<i32>,
    loan: Option<Borrowed>,
    note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_state: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    authors: Vec<Writer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    first_published: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recording: Option<Recording>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) chapter_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    started_in: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    estimate: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct SectionInfo {
    pub(in crate::api) href: String,
    pub(in crate::api) index: i32,
    pub(in crate::api) length: i32,
    pub(in crate::api) chapter: Option<i32>,
    minutes: i32,
    notes: i32,
    words: i32,
    completed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) depth: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) opening: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) picture: bool,
}

impl SectionInfo {
    pub(super) fn plain(href: String, index: i32, length: i32) -> Self {
        Self {
            href,
            index,
            length,
            chapter: None,
            minutes: 0,
            notes: 0,
            words: 0,
            completed: false,
            title: None,
            depth: None,
            opening: None,
            picture: false,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EnrichmentItem {
    field_key: String,
    title: String,
    category: &'static str,
    value_text: String,
    quote: String,
    quote_href: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CinemaNote {
    id: String,
    title: String,
    book_title: String,
    chapter: String,
    body: String,
    created_at: i64,
    kind: &'static str,
    quote: Option<String>,
    book_id: Option<String>,
    href: Option<String>,
    revision: Option<i32>,
    review: Option<Value>,
    placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
}

#[derive(Debug, Serialize)]
pub(in crate::api) struct BookSeries {
    #[serde(serialize_with = "provider_json")]
    id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) number: Option<JavaDouble>,
    books: Vec<ShelfBook>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct PrintedStart {
    pub(super) title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) number: Option<i32>,
    pub(super) href: String,
    pub(super) offset: i32,
    pub(super) listed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct BookDetail {
    pub(in crate::api) book: CinemaBook,
    pub(super) can_read: bool,
    pub(in crate::api) sections: Vec<SectionInfo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) contents: Vec<Entry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) printed_chapters: Vec<PrintedStart>,
    enrichments: Vec<EnrichmentItem>,
    notes: Vec<CinemaNote>,
    pub(in crate::api) about: Option<About>,
    pub(in crate::api) series: Option<BookSeries>,
    #[serde(skip)]
    pub(super) place: Place,
}

pub(super) struct Facts {
    pub(super) book: Book,
    pub(super) rows: Vec<Book>,
    pub(super) shelf: Vec<ShelfBook>,
    recording: Option<Recording>,
    view: View,
}

type Listed = (Book, Option<Recording>);

async fn listed<S: Services>(api: &Arc<Api<S>>, reader: &Reader, view: View, id: &str) -> Result<Option<Listed>, Stop> {
    let (p, b) = (reader.grant.id.clone(), id.to_owned());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let Some(book) = listed_in::<S>(db, &view, &b)? else {
                    return Ok(None);
                };
                let recording = S::LibraryRecordings::recordings(db, &view, &p, &[&b])?.remove(&b);
                Ok(Some((book, recording)))
            })
        })
        .await?)
}

pub(super) fn listed_in<S: Services>(db: &Connection, view: &View, id: &str) -> wordperch_store::Result<Option<Book>> {
    let only = Query {
        only: Some(vec![id.to_owned()]),
        limit: 1,
        ..Query::default()
    };
    Ok(S::LibraryCatalogQuery::view_books(view, db, &only)?.rows.pop())
}

pub(super) async fn facts<S: Services>(api: &Arc<Api<S>>, reader: &Reader, id: &str) -> Result<Option<Facts>, Stop> {
    let upstream = super::super::catalog::combined(api, reader).await?;
    let view = upstream.view();
    let Some((book, recording)) = listed(api, reader, view.clone(), id).await? else {
        return Ok(None);
    };
    if book.series_books <= 1 {
        return Ok(Some(Facts {
            book,
            rows: Vec::new(),
            shelf: Vec::new(),
            recording,
            view,
        }));
    }

    let (p, seen, libraries, series) = (
        reader.grant.id.clone(),
        view.clone(),
        upstream.libraries.clone(),
        book.upstream_series.clone(),
    );
    let (rows, shelf) = api
        .db(move |store| {
            store.read(|db| {
                let states = S::LibraryCatalogStates::reading_states(db, &p, view.limit())?;
                let query = Query {
                    series: Some(series),
                    sort: "series".into(),
                    limit: 500,
                    ..Query::default()
                };
                let rows = S::LibraryCatalogQuery::view_books(&view, db, &query)?.rows;
                let mut shelf: Vec<ShelfBook> = rows
                    .iter()
                    .map(|r| shelf_book(r, &libraries, states.get(&r.id)))
                    .collect();
                add_own_facts::<S>(db, &view, &p, &mut shelf)?;
                Ok((rows, shelf))
            })
        })
        .await?;
    Ok(Some(Facts {
        book,
        rows,
        shelf,
        recording,
        view: seen,
    }))
}

struct Opened {
    title: String,
    label: String,
    can_read: bool,
    about: Option<About>,
    authors: Vec<Writer>,
    place: Place,
    recording: Option<Recording>,
    view: View,
}

async fn opened<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: &str,
    facts: Option<&Facts>,
) -> Result<Opened, Stop> {
    let (own, loan) = book_copy(api, reader, id).await?;
    let meta = match facts {
        Some(_) => None,
        None => own
            .upstream
            .kavita
            .metadata(&own.upstream.key, &own.series.id)
            .await
            .ok(),
    };
    let own = closed(api, reader, loan.as_ref(), Ok(own)).await?;
    let recording = facts.and_then(|facts| facts.recording.clone());
    Ok(Opened {
        place: Place::of(&own, loan.is_some()),
        label: own.label(),
        can_read: own.upstream.can_download && !recording.as_ref().is_some_and(|recording| recording.alone),
        recording,
        view: facts.map_or_else(|| own.upstream.view(), |facts| facts.view.clone()),
        about: facts
            .map(|f| about::of_book::<S>(&f.book))
            .or_else(|| meta.as_ref().and_then(about::of_series::<S>)),
        authors: facts.map_or_else(Vec::new, |facts| book_authors(&facts.book.writers)),
        title: own.title,
    })
}

pub(in crate::api) async fn book_detail<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: &str,
    display: bool,
) -> Result<BookDetail, Stop> {
    let facts = facts(api, reader, id).await?;
    let opened = opened(api, reader, id, facts.as_ref()).await?;
    let (p, b) = (reader.grant.id.clone(), id.to_owned());
    let prepared = api
        .db(move |store| {
            store.read(|db| Ok(S::LibraryCatalogStates::summaries(db, &p, std::slice::from_ref(&b))?.contains_key(&b)))
        })
        .await?;
    if !prepared && opened.can_read {
        prepare::prepare_within(api, reader, id, PATIENCE).await;
    }
    let series = facts.filter(|f| f.shelf.len() > 1).map(|f| BookSeries {
        id: f.book.upstream_series,
        name: f.book.series_name.unwrap_or(f.book.title),
        number: f.book.number.map(JavaDouble),
        books: f.shelf,
    });
    let cover = if display {
        format!("display/covers/{id}")
    } else {
        format!("books/{id}/cover")
    };
    let (reader, id) = (reader.clone(), id.to_owned());
    let mut detail = api
        .db(move |store| {
            store.write(|tx| {
                prepare::require_current::<S>(tx, &reader)?;
                page::<S>(tx, &reader, &id, &opened, cover)
            })
        })
        .await?;
    detail.series = series;
    names::name(api, &mut detail).await;
    Ok(detail)
}

fn page<S: Services>(
    tx: &Connection,
    reader: &Reader,
    id: &str,
    opened: &Opened,
    cover: String,
) -> wordperch_store::Result<BookDetail> {
    let p = reader.grant.id.as_str();
    let summary = S::LibraryCatalogStates::summaries(tx, p, &[id.to_owned()])?.remove(id);
    let mut book = cinema_book(id, &opened.title, &opened.label, summary.as_ref(), cover);
    if let Some(writer) = opened.about.as_ref().and_then(|a| a.writers.first()) {
        book.author = Some(writer.clone());
    }
    library_progress::<S>(tx, p, id, (summary.as_ref(), opened.view.limit()), &mut book)?;
    if let Some(loan) = S::LibraryLoans::open(tx, p, id, now())? {
        book.loan = Some(Borrowed {
            lender: S::LibraryLoans::reader_name(tx, &loan.lender)?,
            id: loan.id,
            due_at: loan.due_at,
            can_renew: !loan.renewed,
        });
    }
    if let Some(recording) = &opened.recording {
        if recording.alone || recording.latest {
            book.progress_percent = recording.percent.unwrap_or(0);
        }
        book.recording = Some(recording.clone());
    }
    if let Some(verdict) = S::ReadingMarks::verdicts(tx, p, &[id])?.remove(id) {
        let finished = book.progress_percent >= FINISHED_PERCENT || S::ReadingMarks::marks(tx, p, id)?.finished;
        book.rating = verdict.rating;
        book.finished_at = verdict.finished_at.filter(|_| finished);
    }
    book.cover_state = S::LibraryCoverChecks::cover_states(tx, p, &[id])?
        .get(id)
        .map(|state| state.name());
    book.authors.clone_from(&opened.authors);
    book.first_published = S::LibraryFirstPublished::first_published(tx, &[id])?.remove(id);
    let mut detail = load_book_detail::<S>(tx, p, book, opened.can_read)?;
    detail.about.clone_from(&opened.about);
    detail.place = opened.place.clone();
    Ok(detail)
}

fn library_progress<S: Services>(
    tx: &Connection,
    principal: &str,
    id: &str,
    (summary, within): (Option<&Summary>, Option<&View>),
    book: &mut CinemaBook,
) -> wordperch_store::Result<()> {
    if summary.is_some_and(|s| s.checkpoint) {
        return Ok(());
    }
    let edition = summary.map(|s| s.edition.as_str());
    let Some(progress) = S::LibraryCatalogStates::library_standing(tx, principal, id, edition, within)? else {
        return Ok(());
    };
    book.progress_percent = progress.percent;
    book.started_in = progress.started_in();
    book.estimate = progress.estimate();
    if let Some(Located {
        place, position: at, ..
    }) = progress.found
    {
        book.section_href = Some(place.href);
        book.offset = place.offset;
        book.chapter = at.chapter;
        book.chapters = Some(at.chapters);
        book.minutes_left = Some(at.minutes_left);
        book.minutes = Some(at.minutes);
        book.words_left = (at.words > 0).then_some(at.words_left);
        book.words = Some(at.words);
        book.chapter_words_left = at.chapter_words_left;
    }
    Ok(())
}

fn cinema_book(id: &str, title: &str, library: &str, summary: Option<&Summary>, cover: String) -> CinemaBook {
    let position = summary.map(|s| s.position);
    CinemaBook {
        id: id.to_owned(),
        title: title.to_owned(),
        library: library.to_owned(),
        author: summary.and_then(|s| s.author.clone()),
        edition_id: summary.map(|s| s.edition.clone()),
        section_href: summary.and_then(|s| s.href.clone()),
        offset: summary.map_or(0, |s| s.offset),
        progress_percent: summary.map_or(0, |s| s.percent),
        cover_path: cover,
        chapter: position.and_then(|p| p.chapter),
        chapters: position.map(|p| p.chapters),
        minutes_left: position.map(|p| p.minutes_left),
        minutes: position.map(|p| p.minutes),
        words_left: position.filter(|p| p.words > 0).map(|p| p.words_left),
        words: position.map(|p| p.words),
        chapter_words_left: position.and_then(|p| p.chapter_words_left),
        loan: None,
        note: None,
        rating: None,
        finished_at: None,
        cover_state: None,
        authors: Vec::new(),
        first_published: None,
        recording: None,
        chapter_title: None,
        started_in: None,
        estimate: false,
    }
}

impl BookDetail {
    pub(super) fn said_in(mut self, language: Language) -> Self {
        for item in &mut self.enrichments {
            item.category = category(&item.field_key, language);
        }
        for note in &mut self.notes {
            notes::say_untitled(note, language);
        }
        self
    }
}

fn category(key: &str, language: Language) -> &'static str {
    let key = key.to_lowercase();
    if key.contains("recap") || key.contains("summary") {
        language.pick("Chapter recap", "Resumen del capítulo")
    } else if key.contains("cast") || key.contains("character") {
        language.pick("The cast", "Los personajes")
    } else if key.contains("quiz") || key.contains("question") {
        language.pick("Chapter quiz", "Cuestionario del capítulo")
    } else {
        language.pick("Book guide", "Guía del libro")
    }
}

fn field_title(key: &str) -> String {
    let spaced = key.replace('_', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn load_book_detail<S: Services>(
    db: &Connection,
    principal: &str,
    book: CinemaBook,
    can_read: bool,
) -> wordperch_store::Result<BookDetail> {
    let own = S::LibraryNotes::for_book(db, principal, &book.id)?;
    let mut detail = BookDetail {
        can_read,
        sections: Vec::new(),
        contents: Vec::new(),
        printed_chapters: Vec::new(),
        enrichments: Vec::new(),
        notes: own.iter().map(|n| note_card(n, &book.title)).collect(),
        about: None,
        series: None,
        place: Place::default(),
        book,
    };
    let Some(edition) = detail.book.edition_id.clone() else {
        return Ok(detail);
    };
    detail.sections = sections::<S>(db, principal, &detail.book.id, &edition)?;
    detail.enrichments = S::StudyEnrichments::read::<S::StudyReading>(db, principal, &edition, false)?
        .fields
        .into_iter()
        .map(|f| EnrichmentItem {
            title: field_title(&f.field_key),
            category: category(&f.field_key, Language::English),
            field_key: f.field_key,
            value_text: f.value_text,
            quote: f.quote,
            quote_href: f.quote_href,
        })
        .collect();
    let mut notes = study_notes::<S>(db, principal, &edition, &detail.book.title)?;
    notes.append(&mut detail.notes);
    detail.notes = notes;
    Ok(detail)
}

fn sections<S: Services>(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
) -> wordperch_store::Result<Vec<SectionInfo>> {
    let mut counts: HashMap<String, i32> = HashMap::new();
    let saved = S::StudyNotes::saved_counts(db, principal, edition)?;
    let own = S::LibraryNotebook::note_counts(db, principal, book)?;
    for (href, n) in saved.into_iter().chain(own) {
        *counts.entry(href).or_insert(0) += n;
    }
    let done: HashSet<String> = S::ReadingEvidence::completed_chapters(db, principal, edition)?
        .into_iter()
        .map(|c| c.href)
        .collect();
    let mut chapter = 0;
    let mut out = Vec::new();
    for (index, section) in S::LibraryCatalogStates::section_words(db, edition)?
        .into_iter()
        .enumerate()
    {
        let (length, words): (i32, i32) = (section.length.wrap(), section.words.wrap());
        let number = (i64::from(length) >= states::CHAPTER_MIN_CHARS).then(|| {
            chapter += 1;
            chapter
        });
        let index = i32::try_from(index).unwrap_or(i32::MAX);
        out.push(SectionInfo {
            chapter: number,
            minutes: S::LibraryCatalogStates::minutes_for(section.length),
            notes: counts.get(&section.href).copied().unwrap_or(0),
            words,
            completed: done.contains(&section.href),
            ..SectionInfo::plain(section.href, index, length)
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
