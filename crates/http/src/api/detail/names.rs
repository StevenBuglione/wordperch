use std::collections::HashMap;
use std::sync::Arc;

use wordperch_content::contents::{Contents, Entry};

use super::super::Api;
use super::super::prepare::contents;
use super::page::{BookDetail, SectionInfo};
use crate::Services;

pub(super) async fn name<S: Services>(api: &Arc<Api<S>>, detail: &mut BookDetail) {
    let Some(edition) = detail.book.edition_id.clone() else {
        return;
    };
    let Some(contents) = contents::of_edition(api, &edition).await else {
        return;
    };
    name_sections(&contents, &mut detail.sections);
    detail.contents = rows(&contents, &detail.sections);
    detail.book.chapter_title = detail.book.section_href.as_ref().and_then(|href| {
        let offset = usize::try_from(detail.book.offset).unwrap_or(0);
        Some(contents.at(href, offset)?.title.clone())
    });
}

pub(super) fn name_sections(contents: &Contents, sections: &mut [SectionInfo]) {
    for section in sections {
        let named = contents.name_of(&section.href);
        section.title = named.map(|entry| entry.title.clone());
        section.depth = named.map(|entry| entry.depth);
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
