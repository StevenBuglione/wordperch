use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use wordperch_accounts::{Error, now};
use wordperch_domain::reading::kavita::{kavita_place, kavita_time};
use wordperch_domain::utf16;
use wordperch_library::catalog::query::{Book, Query};
use wordperch_library::catalog::states::{self, Summary};
use wordperch_library::catalog::text;
use wordperch_library::loans;
use wordperch_library::notes::{self, Note};
use wordperch_library::shelves::JavaDouble;
use wordperch_reading::{evidence, position};

use super::super::Api;
use super::super::account::Stop;
use super::super::annotations::Borrowed;
use super::super::book::{book_copy, closed};
use super::super::browse::{ShelfBook, provider_json, shelf_book};
use super::super::catalog::{Reader, with_upstream};
use super::super::prepare;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct CinemaBook {
    pub(in crate::api) id: String,
    pub(in crate::api) title: String,
    pub(in crate::api) library: String,
    pub(in crate::api) author: Option<String>,
    pub(in crate::api) edition_id: Option<String>,
    section_href: Option<String>,
    pub(in crate::api) progress_percent: i32,
    cover_path: String,
    pub(in crate::api) chapter: Option<i32>,
    pub(in crate::api) chapters: Option<i32>,
    minutes_left: Option<i32>,
    minutes: Option<i32>,
    words_left: Option<i32>,
    words: Option<i32>,
    loan: Option<Borrowed>,
    note: Option<String>,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct About {
    pub(in crate::api) summary: Option<String>,
    pub(in crate::api) genres: Vec<String>,
    pub(in crate::api) year: Option<i32>,
    writers: Vec<String>,
    language: Option<String>,
    isbn: Option<String>,
    pages: Option<i32>,
    words: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(in crate::api) struct BookSeries {
    #[serde(serialize_with = "provider_json")]
    id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) number: Option<JavaDouble>,
    books: Vec<ShelfBook>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct BookDetail {
    pub(in crate::api) book: CinemaBook,
    can_read: bool,
    pub(in crate::api) sections: Vec<SectionInfo>,
    enrichments: Vec<EnrichmentItem>,
    notes: Vec<CinemaNote>,
    pub(in crate::api) about: Option<About>,
    pub(in crate::api) series: Option<BookSeries>,
}

pub(super) struct Facts {
    pub(super) book: Book,
    pub(super) rows: Vec<Book>,
    pub(super) shelf: Vec<ShelfBook>,
}

pub(super) async fn facts(api: &Arc<Api>, reader: &Reader, id: &str) -> Result<Option<Facts>, Stop> {
    let (c, b) = (reader.connection.clone(), id.to_owned());
    let listed = api
        .db(move |store| store.read(|db| Ok(wordperch_library::catalog::query::book(db, &c, &b)?)))
        .await?;
    let Some(book) = listed else {
        return Ok(None);
    };
    if book.series_books <= 1 {
        return Ok(Some(Facts {
            book,
            rows: Vec::new(),
            shelf: Vec::new(),
        }));
    }
    let upstream = with_upstream(api, reader).await?;
    let view = upstream.view(&reader.connection);
    let (p, c, libraries, series) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
        book.upstream_series.clone(),
    );
    let (rows, shelf) = api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                let query = Query {
                    series: Some(series),
                    sort: "series".into(),
                    limit: 500,
                    ..Query::default()
                };
                let rows = view.books(db, &query)?.rows;
                let shelf = rows
                    .iter()
                    .map(|r| shelf_book(r, &libraries, states.get(&r.id)))
                    .collect();
                Ok((rows, shelf))
            })
        })
        .await?;
    Ok(Some(Facts { book, rows, shelf }))
}

fn about_of_book(book: &Book) -> About {
    About {
        summary: book.summary.clone(),
        genres: book.genres.iter().take(4).cloned().collect(),
        year: book.year,
        writers: book.writers.iter().take(4).map(|(_, name)| name.clone()).collect(),
        language: book.language.clone(),
        isbn: book.isbn.clone(),
        pages: Some(book.pages).filter(|p| *p > 0),
        words: Some(book.word_count).filter(|w| *w > 0),
    }
}

fn about_of_series(meta: &wordperch_library_protocol::SeriesMetadata) -> Option<About> {
    let summary = meta
        .summary
        .as_deref()
        .map(|s| utf16::take(&text::plain_text(s), 1200).into_owned())
        .filter(|s| !utf16::is_blank(s));
    let mut seen = HashSet::new();
    let genres: Vec<String> = meta
        .genres
        .iter()
        .filter_map(|g| text::genre_name(g))
        .filter(|g| seen.insert(g.to_lowercase()))
        .take(4)
        .collect();
    let writers: Vec<String> = meta
        .writers
        .iter()
        .map(|w| utf16::trim(w))
        .filter(|w| !w.is_empty())
        .take(4)
        .map(str::to_owned)
        .collect();
    let year = meta.release_year.filter(|y| (1..=9999).contains(y));
    (summary.is_some() || !genres.is_empty() || year.is_some() || !writers.is_empty()).then_some(About {
        summary,
        genres,
        year,
        writers,
        language: None,
        isbn: None,
        pages: None,
        words: None,
    })
}

struct Opened {
    title: String,
    label: String,
    can_read: bool,
    about: Option<About>,
}

async fn opened(api: &Arc<Api>, reader: &Reader, id: &str, facts: Option<&Facts>) -> Result<Opened, Stop> {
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
    Ok(Opened {
        label: own.label(),
        can_read: own.upstream.can_download,
        about: facts
            .map(|f| about_of_book(&f.book))
            .or_else(|| meta.as_ref().and_then(about_of_series)),
        title: own.title,
    })
}

pub(in crate::api) async fn book_detail(
    api: &Arc<Api>,
    reader: &Reader,
    id: &str,
    display: bool,
) -> Result<BookDetail, Stop> {
    let facts = facts(api, reader, id).await?;
    let opened = opened(api, reader, id, facts.as_ref()).await?;
    let (p, b) = (reader.grant.id.clone(), id.to_owned());
    let prepared = api
        .db(move |store| store.read(|db| Ok(states::summaries(db, &p, std::slice::from_ref(&b))?.contains_key(&b))))
        .await?;
    if !prepared && opened.can_read {
        let _ = prepare::prepare(api, reader, id, true).await;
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
                if !prepare::still(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                page(tx, &reader, &id, &opened, cover)
            })
        })
        .await?;
    detail.series = series;
    Ok(detail)
}

fn page(
    tx: &Connection,
    reader: &Reader,
    id: &str,
    opened: &Opened,
    cover: String,
) -> wordperch_accounts::Result<BookDetail> {
    let p = reader.grant.id.as_str();
    let summary = states::summaries(tx, p, &[id.to_owned()])?.remove(id);
    let mut book = cinema_book(id, &opened.title, &opened.label, summary.as_ref(), cover);
    if let Some(writer) = opened.about.as_ref().and_then(|a| a.writers.first()) {
        book.author = Some(writer.clone());
    }
    kavita_progress(tx, reader, id, summary.as_ref(), &mut book)?;
    if let Some(loan) = loans::open(tx, p, id, now())? {
        book.loan = Some(Borrowed {
            lender: loans::reader_name(tx, &loan.lender)?,
            id: loan.id,
            due_at: loan.due_at,
            can_renew: !loan.renewed,
        });
    }
    let mut detail = load_book_detail(tx, p, book, opened.can_read)?;
    detail.about.clone_from(&opened.about);
    Ok(detail)
}

fn kavita_progress(
    tx: &Connection,
    reader: &Reader,
    id: &str,
    summary: Option<&Summary>,
    book: &mut CinemaBook,
) -> wordperch_accounts::Result<()> {
    let progress = position::kavita_progress(tx, &reader.grant.id, &reader.connection, id)
        .ok()
        .flatten()
        .filter(|p| p.pages > 0 && p.pages_read > 0)
        .filter(|p| {
            summary.is_none_or(|s| !s.checkpoint)
                || kavita_time(p.last_read_at.as_deref()) > summary.map_or(0, |s| s.saved_at)
        });
    let Some(progress) = progress else {
        return Ok(());
    };
    book.progress_percent = (progress.pages_read.wrapping_mul(100) / progress.pages).clamp(1, 100);
    let Some(summary) = summary else {
        return Ok(());
    };
    let hrefs = position::section_hrefs(tx, &summary.edition)?;
    if let Some(place) = kavita_place(&hrefs, Some(&progress)) {
        let at = states::position(tx, &summary.edition, Some(&place.href), 0)?;
        book.section_href = Some(place.href);
        book.chapter = at.chapter;
        book.chapters = Some(at.chapters);
        book.minutes_left = Some(at.minutes_left);
        book.minutes = Some(at.minutes);
        book.words_left = Some(at.words_left);
        book.words = Some(at.words);
        book.progress_percent = at.percent.clamp(1, 100);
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
        progress_percent: summary.map_or(0, |s| s.percent),
        cover_path: cover,
        chapter: position.and_then(|p| p.chapter),
        chapters: position.map(|p| p.chapters),
        minutes_left: position.map(|p| p.minutes_left),
        minutes: position.map(|p| p.minutes),
        words_left: position.map(|p| p.words_left),
        words: position.map(|p| p.words),
        loan: None,
        note: None,
    }
}

fn category(key: &str) -> &'static str {
    let key = key.to_lowercase();
    if key.contains("recap") || key.contains("summary") {
        "Chapter recap"
    } else if key.contains("cast") || key.contains("character") {
        "The cast"
    } else if key.contains("quiz") || key.contains("question") {
        "Chapter quiz"
    } else {
        "Book guide"
    }
}

fn field_title(key: &str) -> String {
    let spaced = key.replace('_', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn load_book_detail(
    db: &Connection,
    principal: &str,
    book: CinemaBook,
    can_read: bool,
) -> wordperch_accounts::Result<BookDetail> {
    let own = notes::for_book(db, principal, &book.id)?;
    let Some(edition) = book.edition_id.clone() else {
        let notes = own.iter().map(|n| note_card(n, &book.title)).collect();
        return Ok(BookDetail {
            book,
            can_read,
            sections: Vec::new(),
            enrichments: Vec::new(),
            notes,
            about: None,
            series: None,
        });
    };
    let sections = sections(db, principal, &book.id, &edition)?;
    let enrichments = wordperch_study::enrichments::read(db, principal, &edition, false)?
        .fields
        .into_iter()
        .map(|f| EnrichmentItem {
            title: field_title(&f.field_key),
            category: category(&f.field_key),
            field_key: f.field_key,
            value_text: f.value_text,
            quote: f.quote,
            quote_href: f.quote_href,
        })
        .collect();
    let mut notes = study_notes(db, principal, &edition, &book.title)?;
    notes.extend(own.iter().map(|n| note_card(n, &book.title)));
    Ok(BookDetail {
        book,
        can_read,
        sections,
        enrichments,
        notes,
        about: None,
        series: None,
    })
}

fn sections(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: &str,
) -> wordperch_accounts::Result<Vec<SectionInfo>> {
    let mut counts: HashMap<String, i32> = HashMap::new();
    for (sql, owner) in [
        (
            "SELECT href, COUNT(*) FROM saved_study_note WHERE principal_id = ? AND edition_id = ? GROUP BY href",
            edition,
        ),
        (
            "SELECT href, COUNT(*) FROM reader_note WHERE principal_id = ? AND book_id = ? GROUP BY href",
            book,
        ),
    ] {
        let rows = db
            .prepare(sql)?
            .query_map([principal, owner], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (href, n) in rows {
            *counts.entry(href).or_insert(0) += n;
        }
    }
    let done: HashSet<String> = evidence::completed_chapters(db, principal, edition)?
        .into_iter()
        .map(|c| c.href)
        .collect();
    let mut chapter = 0;
    let mut out = Vec::new();
    for (index, section) in states::section_words(db, edition)?.into_iter().enumerate() {
        #[expect(clippy::cast_possible_truncation, reason = "a count's low 32 bits, wrapping")]
        let (length, words) = (section.length as i32, section.words as i32);
        let number = (i64::from(length) >= states::CHAPTER_MIN_CHARS).then(|| {
            chapter += 1;
            chapter
        });
        out.push(SectionInfo {
            index: i32::try_from(index).unwrap_or(i32::MAX),
            length,
            chapter: number,
            minutes: states::minutes_for(section.length),
            notes: counts.get(&section.href).copied().unwrap_or(0),
            words,
            completed: done.contains(&section.href),
            href: section.href,
        });
    }
    Ok(out)
}

fn study_notes(
    db: &Connection,
    principal: &str,
    edition: &str,
    title: &str,
) -> wordperch_accounts::Result<Vec<CinemaNote>> {
    let rows = db
        .prepare(
            "SELECT id, href, content, created_at FROM saved_study_note WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC LIMIT 24",
        )?
        .query_map([principal, edition], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, href, content, created_at)| {
            let raw = utf16::trim(&content);
            let first = utf16::lines(raw).first().map_or("", |line| {
                let line = utf16::trim(line);
                utf16::trim(line.strip_prefix('#').unwrap_or(line))
            });
            let heading = if first.is_empty() { "Study note" } else { first };
            CinemaNote {
                id,
                title: utf16::take(heading, 80).into_owned(),
                book_title: title.to_owned(),
                chapter: href,
                body: utf16::take(raw, 480).into_owned(),
                created_at,
                kind: "study",
                quote: None,
                book_id: None,
                href: None,
                revision: None,
                review: None,
                placement: None,
            }
        })
        .collect())
}

fn note_card(note: &Note, title: &str) -> CinemaNote {
    let chapter = note.chapter.map(|c| format!("Chapter {c}"));
    CinemaNote {
        id: note.id.clone(),
        title: chapter.clone().unwrap_or_else(|| "Highlight".into()),
        book_title: title.to_owned(),
        chapter: chapter.unwrap_or_else(|| note.href.clone()),
        body: note.body.clone(),
        created_at: note.updated_at,
        kind: if utf16::is_blank(&note.body) {
            "highlight"
        } else {
            "note"
        },
        quote: Some(note.quote.clone()),
        book_id: Some(note.book_id.clone()),
        href: note
            .placement
            .is_none()
            .then(|| format!("{}#{}", note.href, note.start)),
        revision: Some(note.revision),
        review: None,
        placement: note.placement.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_sorts_enrichments() {
        assert_eq!(field_title("chapter_recap"), "Chapter recap");
        assert_eq!(field_title(""), "");
        assert_eq!(category("chapter_RECAP"), "Chapter recap");
        assert_eq!(category("main_characters"), "The cast");
        assert_eq!(category("quiz"), "Chapter quiz");
        assert_eq!(category("themes"), "Book guide");
    }
}
