use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use wordperch_intelligence_api::rules::debrief::Part;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::printed::{Printed as _, Stretch, chapters_are_printed};

use super::super::lock;
use super::super::pages::Lru;
use super::{Place, Spot, spots, with_contents};
use crate::Services;
use crate::api::Api;

const BOOKS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Here {
    pub(super) number: Option<i32>,
    pub(super) title: Option<String>,
    pub(super) words_left: i32,
}

#[derive(Debug)]
pub(super) struct Chapters {
    stretches: Vec<Stretch>,
    pub(super) count: i32,
}

#[derive(Debug)]
pub(super) struct Known {
    pub(super) chapters: Option<Chapters>,
    pub(super) digest: Option<String>,
}

#[derive(Debug)]
pub(super) struct Books {
    read: Lru<Arc<Known>>,
    changes: u64,
}

impl Default for Books {
    fn default() -> Self {
        Self {
            read: Lru::new(BOOKS),
            changes: 0,
        }
    }
}

fn left(stretch: &Stretch, offset: i32) -> i64 {
    let whole = i64::from(stretch.ends - stretch.offset);
    let rest = i64::from((stretch.ends - offset).max(0));
    match whole {
        0 => 0,
        whole => (stretch.words * rest + whole - 1) / whole,
    }
}

impl Chapters {
    pub(super) fn of(stretches: Vec<Stretch>) -> Option<Self> {
        let several = chapters_are_printed(&stretches);
        let count = stretches.iter().filter(|one| one.starts && one.listed).count();
        several.then(|| Self {
            stretches,
            count: i32::try_from(count).unwrap_or(i32::MAX),
        })
    }

    fn stretch(&self, href: &str, offset: i32) -> Option<usize> {
        let holds = |one: &Stretch| one.offset <= offset && one.href == href;
        self.stretches.iter().rposition(holds)
    }

    pub(super) fn around(&self, href: &str, offset: i32) -> Option<(Option<i32>, Vec<Part>)> {
        let at = self.stretch(href, offset)?;
        let first = self.stretches.get(..=at)?.iter().rposition(|one| one.starts)?;
        let (begins, after) = self.stretches.get(first..)?.split_first()?;
        let going_on = after.iter().take_while(|one| !one.starts);
        let own: Vec<&Stretch> = std::iter::once(begins).chain(going_on).collect();
        let parts = own.iter().map(|one| Part {
            href: one.href.clone(),
            start: one.offset,
            end: one.ends,
        });
        Some((own.last()?.number, parts.collect()))
    }

    pub(super) fn at(&self, href: &str, offset: i32) -> Option<Here> {
        let at = self.stretch(href, offset)?;
        let (stretch, after) = self.stretches.get(at..)?.split_first()?;
        let going_on = after.iter().take_while(|one| !one.starts).map(|one| one.words);
        Some(Here {
            number: stretch.number,
            title: stretch.title.clone(),
            words_left: i32::try_from(left(stretch, offset) + going_on.sum::<i64>()).unwrap_or(i32::MAX),
        })
    }
}

pub(super) fn remembered<S: Services>(api: &Api<S>, places: &[Option<Spot<'_>>]) -> (Vec<Option<Arc<Known>>>, u64) {
    let mut kept = lock(&api.prepare.contents.chapters);
    let known = places
        .iter()
        .map(|place| kept.read.get(place.as_ref()?.edition))
        .collect();
    (known, kept.changes)
}

pub(super) fn look_up<S: Services>(
    api: &Api<S>,
    db: &rusqlite::Connection,
    places: &[Option<Place>],
) -> wordperch_store::Result<Vec<Option<Arc<Known>>>> {
    let (mut found, changes) = remembered(api, &spots(places));
    let unread = |(place, known): (&Option<Place>, &Option<Arc<Known>>)| match known {
        Some(_) => None,
        None => Some(place.as_ref()?.edition.clone()),
    };
    let unread: HashSet<String> = places.iter().zip(&found).filter_map(unread).collect();
    if unread.is_empty() {
        return Ok(found);
    }
    let unread: Vec<String> = unread.into_iter().collect();
    let mut rows = S::ReadingPrinted::stretches(db, &unread)?;
    let mut read = HashMap::with_capacity(unread.len());
    for edition in unread {
        let Some((digest, version)) = S::ReadingEdition::source(db, &edition)? else {
            continue;
        };
        let known = Known {
            chapters: Chapters::of(rows.remove(&edition).unwrap_or_default()),
            digest: with_contents::<S>(digest, &version),
        };
        read.insert(edition, Arc::new(known));
    }
    for (place, known) in places.iter().zip(&mut found) {
        if let (Some(place), None) = (place, &known) {
            *known = read.get(&place.edition).cloned();
        }
    }
    let mut kept = lock(&api.prepare.contents.chapters);
    if kept.changes == changes {
        for (edition, known) in read {
            kept.read.put(edition, known);
        }
    }
    Ok(found)
}

pub(super) fn forget<S: Services>(api: &Api<S>, edition: &str) {
    let mut kept = lock(&api.prepare.contents.chapters);
    kept.changes += 1;
    kept.read.remove(edition);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretch(href: &str, place: (i32, i32), number: i32, starts: bool, words: i64) -> Stretch {
        Stretch {
            href: href.into(),
            offset: place.0,
            ends: place.1,
            number: Some(number),
            title: Some(format!("Chapter {number}")),
            starts,
            listed: true,
            words,
        }
    }

    #[test]
    fn the_words_left_go_on_into_the_next_file() {
        let chapters = Chapters::of(vec![
            stretch("one", (0, 1000), 1, true, 200),
            stretch("one", (1000, 3000), 2, true, 400),
            stretch("two", (0, 500), 2, false, 100),
            stretch("two", (500, 1500), 3, true, 200),
        ])
        .unwrap();
        assert_eq!(chapters.count, 3);
        let left = |href, offset| {
            chapters
                .at(href, offset)
                .map(|here| (here.number.unwrap(), here.words_left))
        };
        assert_eq!(left("one", 0), Some((1, 200)));
        assert_eq!(left("one", 2000), Some((2, 300)));
        assert_eq!(left("two", 499), Some((2, 1)), "the last letters are still some words");
        assert_eq!(left("two", 500), Some((3, 200)));
        assert_eq!(left("three", 0), None);
    }

    #[test]
    fn a_parts_own_page_has_its_name_and_the_words_and_place_of_the_chapter_it_opens() {
        let part = Stretch {
            number: None,
            title: Some("Part One".into()),
            ..stretch("one", (0, 100), 1, true, 20)
        };
        let chapters = Chapters::of(vec![
            part,
            stretch("two", (0, 1000), 1, false, 200),
            stretch("three", (0, 1000), 2, true, 200),
        ])
        .unwrap();
        let here = chapters.at("one", 0).unwrap();
        assert_eq!((here.number, here.title.as_deref()), (None, Some("Part One")));
        assert_eq!((here.words_left, chapters.count), (220, 2));
        let (number, parts) = chapters.around("one", 0).unwrap();
        assert_eq!((number, parts.len()), (Some(1), 2));
    }

    #[test]
    fn numbers_that_begin_after_an_introduction_are_not_the_files_count() {
        let mut opening = stretch("one", (0, 1000), 1, true, 200);
        (opening.number, opening.listed) = (None, false);
        let first = stretch("two", (0, 1000), 1, true, 200);
        let second = stretch("three", (0, 1000), 2, true, 200);
        let chapters = Chapters::of(vec![opening.clone(), first, second]).unwrap();
        assert_eq!(chapters.at("one", 5).unwrap().number, None);
        assert_eq!((chapters.at("three", 5).unwrap().number, chapters.count), (Some(2), 2));
        assert!(Chapters::of(vec![opening]).is_none(), "nothing is numbered");
        assert!(Chapters::of(Vec::new()).is_none());
    }

    #[test]
    fn a_chapter_that_goes_on_in_further_files_is_one_with_all_its_words() {
        let chapters = Chapters::of(vec![
            stretch("one", (0, 1000), 1, true, 200),
            stretch("two", (0, 1000), 1, false, 200),
            stretch("three", (0, 1000), 2, true, 200),
        ])
        .unwrap();
        let here = chapters.at("one", 500).unwrap();
        assert_eq!((here.number, here.words_left, chapters.count), (Some(1), 300, 2));
        let (number, parts) = chapters.around("two", 5).unwrap();
        let files: Vec<&str> = parts.iter().map(|part| part.href.as_str()).collect();
        assert_eq!((number, files), (Some(1), vec!["one", "two"]));
    }
}
