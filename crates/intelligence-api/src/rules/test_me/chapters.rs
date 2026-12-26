use std::collections::HashSet;

use wordperch_content::contents::Contents;

use super::super::numbers::{Chapter, Name, Names, Numbers, in_paragraphs};
use super::super::returning::{Ask, Cited, Line};
use super::super::scope::Scope;
use super::{Kept, Question};
use crate::rules::text::int;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chapters {
    pub(super) limit: Scope,
    pub(super) numbered: Vec<Chapter>,
    pub(super) named: Vec<(i32, Name)>,
    pub(super) path: Vec<Line<Cited>>,
    pub(super) ask: Option<Ask<Cited>>,
}

pub fn chapters(
    limit: &Scope,
    kept: Kept<'_>,
    place: Option<(&str, i32)>,
    (book, contents): (&str, Option<&Contents>),
) -> Chapters {
    let printed = Numbers::of(contents);
    let names = if printed.is_empty() {
        Names::of(contents, book)
    } else {
        Names::default()
    };
    let numbers = if printed.is_empty() { &names.places } else { &printed };
    let limit = numbers.scope(&in_paragraphs(limit), place);
    let read = numbers.read(&limit, place);
    let name = |chapter: &Chapter| Some((chapter.number, names.name(chapter.number)?.clone()));
    let path = |told: &super::Told<Cited>| told.clone().numbered(numbers).path;
    Chapters {
        limit,
        named: read.iter().filter_map(name).collect(),
        numbered: if printed.is_empty() { Vec::new() } else { read },
        path: kept.told.map_or_else(Vec::new, path),
        ask: kept.ask.map(|ask| ask.clone().numbered(numbers)),
    }
}

impl Chapters {
    pub(super) const fn len(&self) -> usize {
        self.numbered.len() + self.named.len()
    }

    pub(super) fn called_the_same(&self) -> HashSet<i32> {
        let mut seen = HashSet::new();
        let again: HashSet<&Name> = self
            .named
            .iter()
            .map(|(_, name)| name)
            .filter(|name| !seen.insert(*name))
            .collect();
        let own = self.named.iter().filter(|(_, name)| again.contains(name));
        own.map(|(chapter, _)| *chapter).collect()
    }

    pub(super) fn finished(&self) -> Option<i32> {
        let finished = self.limit.up_to? - 1;
        (finished > 0 && !self.called_the_same().contains(&finished)).then_some(finished)
    }

    pub(super) fn newest(&self) -> Option<i32> {
        self.limit.up_to.filter(|_| !self.numbered.is_empty())
    }

    pub(super) fn name(&self, chapter: i32) -> Option<&Name> {
        let own = self.named.iter().find(|(own, _)| *own == chapter);
        own.map(|(_, name)| name)
    }

    fn at(&self, chapter: i32) -> Option<i32> {
        self.named.iter().position(|(own, _)| *own == chapter).map(int)
    }

    pub(super) fn by_name(&self, questions: &mut [Question]) {
        if !self.numbered.is_empty() {
            return;
        }
        for question in questions {
            question.name = self.at(question.from.spot.chapter);
            question.from.spot.chapter = 0;
            question.chapter = None;
            for choice in &mut question.choices {
                choice.name = choice.chapter.take().and_then(|chapter| self.at(chapter));
            }
        }
    }
}
