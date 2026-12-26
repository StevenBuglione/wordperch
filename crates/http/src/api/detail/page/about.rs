use serde::Serialize;
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::Book;
use wordperch_library_api::catalog::text::Text as _;

use crate::Services;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct About {
    pub(in crate::api) summary: Option<String>,
    pub(in crate::api) genres: Vec<String>,
    pub(in crate::api) year: Option<i32>,
    pub(super) writers: Vec<String>,
    pub(super) language: Option<String>,
    pub(super) isbn: Option<String>,
    pub(super) pages: Option<i32>,
    pub(super) words: Option<i64>,
}

pub(super) fn of_book<S: Services>(book: &Book) -> About {
    About {
        summary: book.summary.clone(),
        genres: S::LibraryCatalogText::genres(&book.genres),
        year: book.year,
        writers: book.writers.iter().take(4).map(|(_, name)| name.clone()).collect(),
        language: book.language.clone(),
        isbn: book.isbn.clone(),
        pages: Some(book.pages).filter(|p| *p > 0),
        words: Some(book.word_count).filter(|w| *w > 0),
    }
}

pub(super) fn of_series<S: Services>(meta: &wordperch_library_provider_api::SeriesMetadata) -> Option<About> {
    let summary = meta
        .summary
        .as_deref()
        .map(|s| utf16::take(&S::LibraryCatalogText::plain_text(s), 1200).into_owned())
        .filter(|s| !utf16::is_blank(s));
    let genres = S::LibraryCatalogText::genres(&meta.genres);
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
