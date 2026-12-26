use std::collections::{HashMap, HashSet};

use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ahead::{Met, Past};
use wordperch_intelligence_api::voice::session::Ahead;

use super::words::{Word, owner, words};
use crate::rules::names::NameIndex;
use crate::rules::pages::{Pages, Slice};
use crate::rules::recap::chapter_title;
use crate::rules::scope::{Passage, Scope};

const LEAST_MENTIONS: usize = 3;
const LONGEST_EXCERPT: usize = 420;
const LONGEST_NAME: usize = 80;
const ENDS: [u16; 4] = [0x2E, 0x21, 0x3F, 0x2026];
const CLOSES: [u16; 5] = [0x22, 0x27, 0x29, 0x2019, 0x201D];

#[derive(Debug)]
struct Line {
    ids: Vec<usize>,
    spans: Vec<(usize, usize)>,
}

#[derive(Debug, Default)]
struct Lines {
    vocabulary: HashMap<String, usize>,
    texts: Vec<Line>,
    places: Vec<Vec<(usize, usize)>>,
}

impl Lines {
    fn known(&mut self, word: String, at: usize) -> usize {
        let next = self.vocabulary.len();
        let id = *self.vocabulary.entry(word).or_insert(next);
        if id == next {
            self.places.push(Vec::new());
        }
        if let Some(places) = self.places.get_mut(id) {
            places.push((self.texts.len(), at));
        }
        id
    }

    fn add(&mut self, text: &str) {
        let found = words(text);
        let spans = found.iter().map(|word| (word.at, word.end)).collect();
        let ids = found.into_iter().enumerate();
        let ids = ids.map(|(at, word)| self.known(word.plain, at)).collect();
        self.texts.push(Line { ids, spans });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Excerpt {
    pub(super) passage: usize,
    from: usize,
    pub(super) chapter: i32,
    pub(super) numbered: bool,
    pub(super) href: String,
    pub(super) start: i32,
    pub(super) end: i32,
    pub(super) text: String,
    pub(super) mark: String,
}

#[derive(Debug)]
pub(in crate::voice) struct Book {
    scope: Scope,
    index: NameIndex,
    pages: Pages,
    vocabulary: HashMap<String, usize>,
    lines: Vec<Line>,
    places: Vec<Vec<(usize, usize)>>,
    names: Vec<(Vec<String>, String)>,
    ahead: Ahead,
    met: Met,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Named<'a> {
    Nothing,
    Unfinished,
    Name { name: &'a str, words: usize },
}

fn offset(at: usize) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}

fn slice(passage: &Passage, (from, to): (usize, usize)) -> String {
    utf16::from_units(passage.text.get(from..to).unwrap_or_default())
}

fn sentence(text: &[u16], (from, to): (usize, usize)) -> (usize, usize) {
    let ends = |at: usize| text.get(at).is_some_and(|unit| ENDS.contains(unit));
    let closes = |at: usize| text.get(at).is_some_and(|unit| CLOSES.contains(unit));
    let blank = |at: usize| {
        text.get(at)
            .is_none_or(|unit| matches!(unit, 0x09 | 0x0A | 0x20 | 0xA0))
    };
    let over = |at: usize| {
        let mut after = at + 1;
        while closes(after) || ends(after) {
            after += 1;
        }
        (ends(at) && blank(after)).then_some(after)
    };
    let mut start = (0..from).rev().find_map(over).unwrap_or(0).min(from);
    while start < from && blank(start) {
        start += 1;
    }
    let last = to.saturating_sub(1);
    let end = (last..text.len()).find_map(over).unwrap_or(text.len());
    (start, end)
}

impl Book {
    pub(in crate::voice) fn new(scope: Scope, title: &str, ahead: Ahead) -> Option<Self> {
        if scope.up_to.is_none() || scope.passages.is_empty() {
            return None;
        }
        let index = NameIndex::new(&scope.passages);
        let texts: Vec<String> = scope.passages.iter().map(|one| utf16::from_units(&one.text)).collect();
        let mut read = Lines::default();
        for text in &texts {
            read.add(text);
        }
        let Lines {
            vocabulary,
            texts: lines,
            places,
        } = read;
        let names = spoken(&index, &scope);
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let met = Met::new(&texts, &[title], scope.up_to);
        Some(Self {
            pages: Pages::new(&scope),
            scope,
            index,
            vocabulary,
            lines,
            places,
            names,
            ahead,
            met,
        })
    }

    pub(super) fn page(&self, excerpt: &Excerpt) -> String {
        let whole = |at: usize| {
            let passage = self.scope.passages.get(at)?;
            let near = passage.href == excerpt.href && passage.text.len() <= LONGEST_EXCERPT;
            near.then(|| utf16::from_units(&passage.text))
        };
        let before = excerpt.passage.checked_sub(1).and_then(whole);
        let after = whole(excerpt.passage + 1);
        let page: Vec<String> = before
            .into_iter()
            .chain([excerpt.text.clone()])
            .chain(after)
            .filter(|text| !utf16::is_blank(text))
            .collect();
        page.join("\n\n")
    }

    pub(super) fn heading(&self, chapter: i32) -> String {
        chapter_title(&self.scope, chapter).unwrap_or_else(|| self.called(chapter))
    }

    pub(super) const fn numbered(&self) -> bool {
        self.scope.numbered
    }

    pub(super) fn called(&self, chapter: i32) -> String {
        self.scope.label(chapter)
    }

    pub(super) fn chapters(&self) -> Vec<(i32, f64)> {
        self.pages
            .chapters()
            .filter(|one| one.number > 0)
            .map(|one| (one.number, self.pages.share(one)))
            .collect()
    }

    pub(super) fn slices(&self, name: &str) -> Vec<Slice> {
        let mut slices = self.pages.of(&self.scope, &self.index, |hit| owner(hit) == name);
        slices.retain(|slice| slice.chapter > 0);
        slices
    }

    pub(super) fn times(&self, name: &str) -> usize {
        self.index.hits.iter().filter(|hit| owner(&hit.name) == name).count()
    }

    pub(super) fn at(&self, excerpt: &Excerpt) -> f64 {
        let place = self.pages.place(&self.scope, excerpt.passage, excerpt.from);
        place.map_or(0.0, |(_, at)| at)
    }

    pub(super) fn moment(&self, names: &[String]) -> Option<Excerpt> {
        let (last, others) = names.split_last()?;
        let hits = || self.index.hits.iter().filter(|hit| owner(&hit.name) == last);
        let line = |passage: usize, at: usize| {
            let there = self.scope.passages.get(passage)?;
            let around = sentence(&there.text, (at, at + 1));
            (around.1 - around.0 <= LONGEST_EXCERPT).then(|| self.excerpt(passage, there, around))
        };
        let together = |one: &Excerpt| others.iter().all(|name| one.mark.contains(name.as_str()));
        let mut lines = hits().filter_map(|hit| line(hit.passage, hit.at));
        lines
            .find(together)
            .or_else(|| hits().find_map(|hit| line(hit.passage, hit.at)))
    }

    fn excerpt(&self, at: usize, passage: &Passage, matched: (usize, usize)) -> Excerpt {
        excerpt(at, passage, matched, self.scope.numbered)
    }

    pub(super) fn known_name(&self, name: &str) -> Option<String> {
        let name = owner(utf16::trim(name));
        self.index
            .hits
            .iter()
            .map(|hit| owner(&hit.name))
            .find(|known| *known == name)
            .map(str::to_owned)
    }

    pub(super) fn past(&self, text: &str) -> Option<Past> {
        let past = self.ahead.judge(&self.met, &[], text).err();
        past.filter(|past| !matches!(past, Past::Script(None) | Past::Unsure(None)))
    }

    #[cfg(test)]
    fn stranger(&self, text: &str) -> Option<String> {
        self.past(text)?.word().map(str::to_owned)
    }

    #[cfg(test)]
    pub(super) fn names(&self) -> &[(Vec<String>, String)] {
        &self.names
    }

    pub(super) fn named(&self, said: &[Word], last: bool) -> Named<'_> {
        let mut found = Named::Nothing;
        for (parts, name) in &self.names {
            let together = parts.iter().zip(said);
            let same = together
                .clone()
                .all(|(part, word)| part == &word.said || part == owner(&word.said));
            if !same {
                continue;
            }
            let words = parts.len();
            let longer = !matches!(found, Named::Name { words: known, .. } if known >= words);
            match (words > said.len(), last) {
                (true, false) => return Named::Unfinished,
                (false, _) if longer => found = Named::Name { name, words },
                (true, true) | (false, _) => {}
            }
        }
        found
    }

    pub(super) fn find(&self, wanted: &[Word]) -> Option<Excerpt> {
        let ids: Option<Vec<usize>> = wanted
            .iter()
            .map(|word| self.vocabulary.get(&word.plain).copied())
            .collect();
        let ids = ids?;
        let (offset, rarest) = ids
            .iter()
            .enumerate()
            .filter_map(|(offset, id)| Some((offset, self.places.get(*id)?)))
            .min_by_key(|(_, places)| places.len())?;
        let (whole, passage, line, at) = rarest.iter().find_map(|(passage, at)| {
            let line = self.lines.get(*passage)?;
            let at = at.checked_sub(offset)?;
            let run = line.ids.get(at..at + ids.len())?;
            (run == ids).then_some((*passage, self.scope.passages.get(*passage)?, line, at))
        })?;
        let first = line.spans.get(at)?.0;
        let last = line.spans.get(at + ids.len() - 1)?.1;
        Some(self.excerpt(whole, passage, (first, last)))
    }
}

fn spoken(index: &NameIndex, scope: &Scope) -> Vec<(Vec<String>, String)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut forms: HashMap<Vec<String>, HashSet<&str>> = HashMap::new();
    for hit in &index.hits {
        let name = owner(&hit.name);
        *counts.entry(name).or_default() += 1;
        let text = scope.passages.get(hit.passage).map(|passage| passage.text.as_slice());
        let after = text.and_then(|text| text.get(hit.at..)).unwrap_or_default();
        let after = utf16::from_units(after.get(..LONGEST_NAME.min(after.len())).unwrap_or_default());
        for form in [name, words(&after).first().map_or("", |word| owner(&word.said))] {
            let parts: Vec<String> = words(form).into_iter().map(|word| word.said).collect();
            if !parts.is_empty() && parts.iter().all(|part| name.contains(part.as_str())) {
                forms.entry(parts).or_default().insert(name);
            }
        }
    }
    let one = forms.into_iter().filter_map(|(parts, names)| {
        let mut names = names.into_iter();
        let name = names.next().filter(|_| names.next().is_none())?;
        (counts.get(name).copied().unwrap_or_default() >= LEAST_MENTIONS).then(|| (parts, name.to_owned()))
    });
    let mut one: Vec<_> = one.collect();
    one.sort();
    one
}

fn excerpt(whole_passage: usize, passage: &Passage, matched: (usize, usize), numbered: bool) -> Excerpt {
    let (whole, around) = ((0, passage.text.len()), sentence(&passage.text, matched));
    let (shown, mark) = if whole.1 <= LONGEST_EXCERPT {
        (whole, around)
    } else if around.1 - around.0 <= LONGEST_EXCERPT {
        (around, matched)
    } else {
        (matched, matched)
    };
    Excerpt {
        passage: whole_passage,
        from: mark.0,
        chapter: passage.chapter,
        numbered: numbered && passage.chapter > 0,
        href: passage.href.clone(),
        start: passage.start + offset(mark.0),
        end: passage.start + offset(mark.1),
        text: slice(passage, shown),
        mark: slice(passage, mark),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::voice::stage) const FIRST: &str =
        "Jory keeps the key to the lighthouse, and nobody else knows where it hangs. Mara asked him twice.";
    const SECOND: &str =
        "That night Mara followed Jory down the stair. The tide was loud at Saltmere, and Jory never looked back.";
    const THIRD: &str = "Mara found the key beside the river. She told Jory nothing at all about it.";

    const UNREAD: &str = "Corin drowned the lighthouse keeper at Thornmouth. Corin never spoke of it.";

    pub(in crate::voice::stage) fn book() -> Book {
        with(&[FIRST, SECOND, THIRD])
    }

    fn ahead(capital_nouns: bool) -> Ahead {
        let unread = [("c4.xhtml".to_owned(), UNREAD.to_owned())];
        let mut ahead = super::super::ahead(&unread, None);
        ahead.capital_nouns = capital_nouns;
        ahead
    }

    pub(in crate::voice::stage) fn read() -> (Scope, &'static str, Ahead) {
        loaded(&[FIRST, SECOND, THIRD])
    }

    pub(in crate::voice::stage) fn with(chapters: &[&str]) -> Book {
        let (scope, title, ahead) = loaded(chapters);
        Book::new(scope, title, ahead).unwrap_or_else(|| unreachable!("the reader has read three chapters"))
    }

    fn loaded(chapters: &[&str]) -> (Scope, &'static str, Ahead) {
        let passage = |(chapter, text): (i32, &&str)| Passage {
            chapter,
            href: format!("c{chapter}.xhtml"),
            start: 10,
            end: 10 + offset(utf16::utf16_len(text)),
            text: text.encode_utf16().collect(),
        };
        let scope = Scope {
            up_to: Some(3),
            numbered: true,
            passages: (1..).zip(chapters).map(passage).collect(),
            notes: Vec::new(),
        };
        (scope, "The Lighthouse", ahead(false))
    }

    #[test]
    fn a_quote_is_found_word_for_word_with_its_sentence_and_place() {
        let book = book();
        let found = book.find(&words("“the tide was LOUD, at Saltmere”"));
        let start = 10 + offset(SECOND.find("The tide").unwrap_or_default());
        assert_eq!(
            found.map(|found| (found.chapter, found.href, found.text, found.mark, found.start)),
            Some((
                2,
                "c2.xhtml".to_owned(),
                SECOND.to_owned(),
                "The tide was loud at Saltmere, and Jory never looked back.".to_owned(),
                start
            )),
            "the place is the sentence's"
        );
        assert_eq!(book.find(&words("the tide was quiet")), None);
        assert_eq!(book.find(&[]), None);
    }

    #[test]
    fn a_long_paragraph_shows_only_the_sentence() {
        let long = format!(
            "{} He hid the lamp under the stair. {}",
            "Rain fell. ".repeat(40),
            "It rained. ".repeat(9)
        );
        let scope = Scope {
            up_to: Some(1),
            numbered: true,
            passages: vec![Passage {
                chapter: 1,
                href: "c1".into(),
                start: 0,
                end: offset(long.len()),
                text: long.encode_utf16().collect(),
            }],
            notes: Vec::new(),
        };
        let found = Book::new(scope, "Rain", Ahead::default()).and_then(|book| book.find(&words("the lamp under the")));
        let found = found.map(|found| (found.text, found.mark));
        assert_eq!(
            found,
            Some(("He hid the lamp under the stair.".into(), "the lamp under the".into()))
        );
    }

    #[test]
    fn only_names_the_reader_has_met_are_known() {
        let book = book();
        let names: Vec<&str> = book.names.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(names, ["Jory", "Mara"], "Saltmere was named once");
        assert_eq!(book.known_name("Jory’s").as_deref(), Some("Jory"));
        assert_eq!(book.known_name("the key"), None);
        assert_eq!(book.stranger("Mara asked for the key and went north"), None);
        assert_eq!(book.stranger("Mara will marry Corin").as_deref(), Some("Corin"));
        assert!(
            book.stranger("Corin did it").is_some(),
            "a new name can open the sentence"
        );
        for asks in [
            "How many nights?",
            "Why? What’s missing?",
            "¿Cuántas noches?",
            "Wie viele?",
            "Whose key?",
        ] {
            assert_eq!(
                book.stranger(asks),
                None,
                "a capital that opens a sentence tells nothing"
            );
        }
        assert_eq!(book.stranger("Who will marry Corin?").as_deref(), Some("Corin"));
    }

    #[test]
    fn where_every_noun_has_a_capital_only_names_ahead_are_strange() {
        let book = Book {
            ahead: ahead(true),
            ..book()
        };
        assert_eq!(book.stranger("Wie viele Nächte wartet Mara?"), None);
        assert_eq!(
            book.stranger("Wie viele Nächte wartet Corin?").as_deref(),
            Some("Corin")
        );
        assert_eq!(book.stranger("Das Haus in Thornmouth").as_deref(), Some("Thornmouth"));
    }

    #[test]
    fn a_reader_who_has_read_nothing_has_no_book_to_show() {
        assert!(Book::new(Scope::default(), "The Lighthouse", Ahead::default()).is_none());
    }
}
