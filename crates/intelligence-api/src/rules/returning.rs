use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use wordperch_core::reading::at as index;

use super::numbers::Numbers;
use super::scope::{Note, Passage, Scope};
use super::text::string;

mod ask;
mod check;
mod earlier;
mod material;
mod plain;

pub use ask::{Ask, Page};
pub(super) use check::points;
pub use check::{asked, told};
pub use material::{Material, material};
pub use plain::{Named, Plain, Remark, last_lines, plain};

pub const RULES: i64 = 1;
pub const FURTHER: i64 = 200;
const SHORT: usize = 75;
const NOW: usize = 140;
const OPEN: usize = 95;
const PRESENT: usize = 70;
const PATH: usize = 60;
const MOST_OPEN: usize = 2;
const MOST_PRESENT: usize = 3;
const MOST_PATH: usize = 6;
const MOST_FROM: usize = 3;

const ALREADY: &str = "## What their page says\n\nThe reader may have just read these lines. Tell the same story in \
your own words, and don't read them out.";

pub type Texts = HashMap<String, Vec<u16>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    pub chapter: i32,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cited {
    #[serde(flatten)]
    pub spot: Spot,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line<P> {
    pub text: String,
    pub from: Vec<P>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Someone<P> {
    pub name: String,
    pub text: String,
    pub from: Vec<P>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told<P> {
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    pub short: Option<Line<P>>,
    pub now: Line<P>,
    pub open: Vec<Line<P>>,
    pub present: Vec<Someone<P>>,
    pub ideas: bool,
    pub path: Vec<Line<P>>,
}

impl Spot {
    pub fn cited(&self, texts: &Texts) -> Option<Cited> {
        let words = texts.get(&self.href)?.get(index(self.start)..index(self.end))?;
        (!words.is_empty()).then(|| Cited {
            spot: self.clone(),
            quote: string(words),
        })
    }

    fn within(&self, limit: &Scope) -> bool {
        limit.passages.iter().any(|read| {
            read.href == self.href && read.start <= self.start && self.start < self.end && self.end <= read.end
        })
    }
}

impl Line<Spot> {
    fn cited(&self, texts: &Texts) -> Option<Line<Cited>> {
        Some(Line {
            text: self.text.clone(),
            from: cited(&self.from, texts)?,
        })
    }
}

impl Told<Spot> {
    fn sources(&self) -> impl Iterator<Item = &Vec<Spot>> {
        let lines = self.short.iter().chain([&self.now]).chain(&self.open).chain(&self.path);
        let people = self.present.iter().map(|one| &one.from);
        lines.map(|line| &line.from).chain(people)
    }

    pub fn spots(&self) -> impl Iterator<Item = &Spot> {
        self.sources().flatten()
    }

    pub fn aloud(&self) -> String {
        let mut lines = vec![format!("- Now: {}", self.now.text)];
        lines.extend(self.open.iter().map(|line| format!("- Still open: {}", line.text)));
        lines.extend(self.present.iter().map(|one| format!("- {}: {}", one.name, one.text)));
        lines.extend(self.path.iter().map(|line| format!("- Before that: {}", line.text)));
        format!("{ALREADY}\n\n{}", lines.join("\n"))
    }

    pub fn within(&self, limit: &Scope) -> bool {
        self.sources()
            .all(|from| !from.is_empty() && from.iter().all(|spot| spot.within(limit)))
    }

    pub fn cited(&self, texts: &Texts) -> Option<Told<Cited>> {
        let every = |lines: &[Line<Spot>]| lines.iter().map(|line| line.cited(texts)).collect::<Option<Vec<_>>>();
        let someone = |one: &Someone<Spot>| {
            Some(Someone {
                name: one.name.clone(),
                text: one.text.clone(),
                from: cited(&one.from, texts)?,
            })
        };
        Some(Told {
            short: match &self.short {
                Some(line) => Some(line.cited(texts)?),
                None => None,
            },
            now: self.now.cited(texts)?,
            open: every(&self.open)?,
            present: self.present.iter().map(someone).collect::<Option<_>>()?,
            ideas: self.ideas,
            path: every(&self.path)?,
        })
    }
}

impl Told<Cited> {
    #[must_use]
    pub fn numbered(mut self, numbers: &Numbers<'_>) -> Self {
        let lines = self.short.iter_mut().chain([&mut self.now]);
        let lines = lines.chain(&mut self.open).chain(&mut self.path);
        let people = self.present.iter_mut().flat_map(|one| &mut one.from);
        for from in lines.flat_map(|line| &mut line.from).chain(people) {
            numbers.put(&mut from.spot);
        }
        self
    }
}

fn cited(from: &[Spot], texts: &Texts) -> Option<Vec<Cited>> {
    from.iter().map(|spot| spot.cited(texts)).collect()
}

pub fn until(scope: &Scope, reached: Option<usize>, (href, offset): (&str, i32)) -> Scope {
    let Some(so_far) = reached.and_then(|last| scope.passages.get(..=last)) else {
        return Scope::default();
    };
    let mut passages = so_far.to_vec();
    if let Some(last) = passages.last_mut()
        && last.href == href
        && last.end > offset
    {
        last.end = offset;
        last.text.truncate(index(offset - last.start));
    }
    passages.retain(|passage| passage.end - passage.start >= 2 && passage.text.len() >= 2);
    let notes = scope
        .notes
        .iter()
        .filter(|note| read(&passages, note))
        .cloned()
        .collect();
    Scope {
        up_to: passages.last().map(|passage| passage.chapter.abs()),
        numbered: scope.numbered,
        passages,
        notes,
    }
}

fn read(passages: &[Passage], note: &Note) -> bool {
    let ends = passages.iter().filter(|passage| passage.href == note.href);
    ends.map(|passage| passage.end).max().is_some_and(|end| note.end <= end)
}

#[cfg(test)]
#[path = "returning/tests.rs"]
mod tests;
