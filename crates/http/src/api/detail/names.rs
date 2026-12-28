use std::collections::HashMap;
use std::sync::Arc;

use wordperch_content::contents::{Contents, Entry};
use wordperch_reading_api::printed::{Stretch, whole_chapters};

use super::super::Api;
use super::super::prepare::contents::{self, Begins, Named, Place};
use super::page::{BookDetail, CinemaBook, PrintedStart, SectionInfo};
use crate::Services;

pub(super) async fn name<S: Services>(api: &Arc<Api<S>>, detail: &mut BookDetail) {
    let Some(edition) = detail.book.edition_id.clone() else {
        return;
    };
    if let Some(contents) = contents::of_edition(api, &edition).await {
        name_sections(&contents, &mut detail.sections);
        if detail.can_read {
            say_openings(api, &edition, &mut detail.sections).await;
        }
        detail.contents = rows(&contents, &detail.sections);
        detail.book.chapter_title = detail.book.section_href.as_ref().and_then(|href| {
            let offset = usize::try_from(detail.book.offset).unwrap_or(0);
            Some(contents.at(href, offset)?.title.clone())
        });
    }
    let printed = contents::printed(api, &edition).await;
    detail.printed_chapters = whole_chapters(&printed).into_iter().filter_map(start).collect();
    say_printed(&edition, printed, &mut detail.book);
}

fn start(stretch: Stretch) -> Option<PrintedStart> {
    let title = stretch.title.filter(|_| stretch.starts)?;
    Some(PrintedStart {
        title,
        number: stretch.number,
        href: stretch.href,
        offset: stretch.offset,
        listed: stretch.listed,
    })
}

fn say_printed(edition: &str, printed: Vec<Stretch>, book: &mut CinemaBook) {
    let place = Place {
        edition: edition.to_owned(),
        href: book.section_href.clone().unwrap_or_default(),
        offset: usize::try_from(book.offset).unwrap_or(0),
    };
    let Some(named) = Named::of(printed, &place) else {
        return;
    };
    book.chapters = named.chapters;
    if book.section_href.is_some() {
        book.chapter = named.number;
        book.chapter_title = named.title;
        book.chapter_words_left = named.words_left;
    }
}

pub(super) fn name_sections(contents: &Contents, sections: &mut [SectionInfo]) {
    for section in sections {
        let named = contents.name_of(&section.href);
        section.title = named.map(|entry| entry.title.clone());
        section.depth = named.map(|entry| entry.depth);
    }
}

pub(super) async fn say_openings<S: Services>(api: &Arc<Api<S>>, edition: &str, sections: &mut [SectionInfo]) {
    let names_none = sections.iter().all(|section| section.title.is_none());
    let unnamed = |section: &SectionInfo| section.title.is_none() && (names_none || section.chapter.is_some());
    if !sections.iter().any(unnamed) {
        return;
    }
    let mut begins = contents::beginnings(api, edition).await;
    for section in sections.iter_mut().filter(|section| unnamed(section)) {
        match begins.remove(&section.href) {
            Some(Begins::Words(words)) => section.opening = Some(words),
            Some(Begins::Picture) => section.picture = true,
            None => {}
        }
    }
}

fn rows(contents: &Contents, sections: &[SectionInfo]) -> Vec<Entry> {
    let lengths: HashMap<&str, usize> = sections
        .iter()
        .map(|s| (s.href.as_str(), usize::try_from(s.length).unwrap_or(0)))
        .collect();
    contents
        .entries()
        .iter()
        .filter_map(|entry| {
            let length = *lengths.get(entry.href.as_str())?;
            Some(Entry {
                offset: entry.offset.min(length),
                ..entry.clone()
            })
        })
        .collect()
}
