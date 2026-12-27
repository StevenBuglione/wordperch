use std::collections::BTreeMap;

use super::book_names::BookNames;
use super::scope::{Scope, order};

const SLICES: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterSize {
    pub number: i32,
    pub from: usize,
    pub size: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    pub chapter: i32,
    pub at: f64,
    pub much: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Pages {
    starts: Vec<usize>,
    chapters: BTreeMap<(i32, bool), ChapterSize>,
    whole: usize,
}

fn part(of: usize, whole: usize) -> f64 {
    let whole = u32::try_from(whole.max(1)).unwrap_or(u32::MAX);
    let share = f64::from(u32::try_from(of).unwrap_or(u32::MAX)) / f64::from(whole);
    (share * 1_000.0).round() / 1_000.0
}

impl Pages {
    pub fn new(scope: &Scope) -> Self {
        let mut pages = Self::default();
        for passage in &scope.passages {
            let chapter = pages.chapters.entry(order(passage.chapter)).or_insert(ChapterSize {
                number: passage.chapter,
                from: pages.whole,
                size: 0,
            });
            chapter.size = pages.whole + passage.text.len() - chapter.from;
            pages.starts.push(pages.whole);
            pages.whole += passage.text.len();
        }
        pages
    }

    pub fn chapters(&self) -> impl Iterator<Item = &ChapterSize> {
        self.chapters.values()
    }

    pub fn share(&self, chapter: &ChapterSize) -> f64 {
        part(chapter.size, self.whole)
    }

    pub fn left(&self, ahead: usize) -> f64 {
        part(ahead, self.whole + ahead)
    }

    pub fn place(&self, scope: &Scope, passage: usize, at: usize) -> Option<(i32, f64)> {
        let chapter = self.chapters.get(&order(scope.passages.get(passage)?.chapter))?;
        let from = (self.starts.get(passage)? + at).saturating_sub(chapter.from);
        Some((chapter.number, part(from, chapter.size)))
    }

    pub fn of(&self, scope: &Scope, names: &BookNames, wanted: impl Fn(&str) -> bool) -> Vec<Slice> {
        let wide = self.whole.div_ceil(SLICES).max(1);
        let mut slices: BTreeMap<((i32, bool), usize), usize> = BTreeMap::new();
        for hit in names.hits.iter().filter(|hit| wanted(&hit.name)) {
            let (Some(passage), Some(start)) = (scope.passages.get(hit.passage), self.starts.get(hit.passage)) else {
                continue;
            };
            *slices
                .entry((order(passage.chapter), (start + hit.at) / wide))
                .or_default() += 1;
        }
        let most = slices.values().copied().max().unwrap_or(1);
        let slice = |((chapter, slice), times): (((i32, bool), usize), usize)| {
            let sized = self.chapters.get(&chapter)?;
            let middle = (slice * wide + wide / 2).clamp(sized.from, sized.from + sized.size);
            Some(Slice {
                chapter: sized.number,
                at: part(middle - sized.from, sized.size),
                much: part(times, most),
            })
        };
        slices.into_iter().filter_map(slice).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::scope::Passage;
    use super::super::text::int;
    use super::*;

    fn scope(chapters: i32, paragraphs: i32) -> Scope {
        let filler = "the rain went on and nobody in the harbour spoke of it again while the lamps burned low. ";
        let mut passages = Vec::new();
        for chapter in 1..=chapters {
            let mut start = 0;
            for at in 0..paragraphs {
                let name = ["", "Later that night Mara saw Jory. Jory laughed. "][usize::from(at % 7 == 3)];
                let text: Vec<u16> = format!("{}{name}{}", filler.repeat(3), filler.repeat(3))
                    .encode_utf16()
                    .collect();
                passages.push(Passage {
                    chapter,
                    href: format!("c{chapter}"),
                    start,
                    end: start + int(text.len()),
                    text: text.clone(),
                });
                start += int(text.len()) + 2;
            }
        }
        Scope {
            up_to: Some(chapters),
            numbered: true,
            passages,
            notes: Vec::new(),
        }
    }

    #[test]
    fn a_name_is_placed_within_each_chapter_the_reader_has_read() {
        let scope = scope(2, 10);
        let (names, pages) = (BookNames::new(&scope), Pages::new(&scope));
        let found = pages.of(&scope, &names, |name| name == "Jory");
        let places: Vec<_> = found
            .iter()
            .map(|slice| (slice.chapter, slice.at > 0.3 && slice.at < 0.4))
            .collect();
        assert_eq!(places, [(1, true), (2, true)]);
        assert_eq!(pages.place(&scope, 10, 0), Some((2, 0.0)));
        assert_eq!(pages.chapters().map(|one| one.number).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(pages.of(&scope, &names, |name| name == "Corin").len(), 0);
    }

    #[test]
    fn a_long_book_is_still_a_small_picture() {
        let chapters = std::env::var("WORDPERCH_LONG_BOOK").map_or(2, |set| set.parse().unwrap_or(60));
        let scope = scope(chapters, 45);
        let began = Instant::now();
        let names = BookNames::new(&scope);
        let indexed = began.elapsed();
        let pages = Pages::new(&scope);
        let found = pages.of(&scope, &names, |name| name == "Jory");
        let units: usize = scope.passages.iter().map(|passage| passage.text.len()).sum();
        println!(
            "{units} characters: names {indexed:?}, places {:?}, {} slices",
            began.elapsed().saturating_sub(indexed),
            found.len()
        );
        assert!((1..=2 * SLICES).contains(&found.len()));
    }
}
