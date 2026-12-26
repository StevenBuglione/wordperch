use std::collections::HashSet;

use serde::Serialize;
use wordperch_content::contents::{Contents, Entry};

use super::printed::{part, printed};
use super::{At, Chapter, DEEPEST, Division, Numbers};
use crate::rules::text::int;

const FEWEST: usize = 3;
const AROUND: &[&str] = &[
    "about the author",
    "about the authors",
    "about the publisher",
    "acknowledgements",
    "acknowledgments",
    "agradecimientos",
    "begin reading",
    "bibliography",
    "colofon",
    "colophon",
    "contents",
    "copyright",
    "copyright notice",
    "copyright page",
    "cover",
    "credits",
    "créditos",
    "danksagung",
    "dankwoord",
    "dedication",
    "endnotes",
    "epigraph",
    "footnotes",
    "foreword",
    "glossary",
    "half title",
    "half title page",
    "illustrations",
    "impressum",
    "index",
    "inhalt",
    "inhaltsverzeichnis",
    "inhoud",
    "list of figures",
    "list of illustrations",
    "list of tables",
    "map",
    "maps",
    "notes",
    "omslag",
    "preface",
    "references",
    "remerciements",
    "sommaire",
    "start",
    "start reading",
    "table des matières",
    "table of contents",
    "text",
    "the full project gutenberg license",
    "title page",
    "titelseite",
    "titlepage",
    "transcriber's note",
    "transcriber's notes",
    "índice",
];
const AROUND_BEGINS: &[&str] = &[
    "also by ",
    "books by ",
    "by the same ",
    "other books by ",
    "praise for ",
];

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Name {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Names<'a> {
    pub(in crate::rules) places: Numbers<'a>,
    pub(in crate::rules) every: Vec<Name>,
}

#[derive(Debug, Clone, Copy)]
struct Node<'a> {
    at: At,
    entry: &'a Entry,
    above: Option<&'a str>,
    holds: usize,
}

fn around(title: &str) -> bool {
    let plain = title
        .trim()
        .trim_end_matches('.')
        .to_lowercase()
        .replace('\u{2019}', "'");
    let plain = plain.replace('-', " ").replace('\u{2122}', "");
    AROUND.contains(&plain.as_str()) || AROUND_BEGINS.iter().any(|begins| plain.starts_with(begins))
}

fn words(text: &str) -> Vec<String> {
    let every = text.split(|c: char| !c.is_alphanumeric());
    every.filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

fn nodes(contents: &Contents) -> Vec<Node<'_>> {
    let mut nodes: Vec<Node<'_>> = Vec::new();
    let mut above: Vec<usize> = Vec::new();
    for entry in contents.entries() {
        above.truncate(entry.depth.into());
        let parent = above.last().copied();
        if let Some(parent) = parent.and_then(|parent| nodes.get_mut(parent)) {
            parent.holds += 1;
        }
        let Some(section) = contents.section(&entry.href) else {
            continue;
        };
        above.push(nodes.len());
        nodes.push(Node {
            at: (section, entry.offset),
            entry,
            above: parent
                .and_then(|parent| nodes.get(parent))
                .map(|parent| parent.entry.title.as_str()),
            holds: 0,
        });
    }
    nodes
}

fn level<'a, 'b>(nodes: &'b [Node<'a>], depth: u8) -> impl Iterator<Item = &'b Node<'a>> {
    nodes
        .iter()
        .filter(move |node| node.entry.depth == depth && !around(&node.entry.title))
}

fn mostly<T>(all: &[T], is: impl Fn(&T) -> bool) -> bool {
    !all.is_empty() && all.iter().filter(|one| is(one)).count() * 2 > all.len()
}

fn chapters_at(nodes: &[Node<'_>]) -> u8 {
    let mut depth = 0;
    while depth < DEEPEST {
        let own: Vec<&Node<'_>> = level(nodes, depth).collect();
        let inside: Vec<&Node<'_>> = level(nodes, depth + 1).collect();
        let holding: Vec<&&Node<'_>> = own.iter().filter(|node| node.holds > 0).collect();
        let wraps = own.len() < FEWEST && inside.len() >= FEWEST;
        let parts = mostly(&holding, |node| part(&node.entry.title));
        let counted = mostly(&inside, |node| printed(&node.entry.title).is_some());
        if inside.is_empty() || !(wraps || parts || counted) {
            break;
        }
        depth += 1;
    }
    depth
}

fn named(nodes: &[&Node<'_>], depth: u8, is_book: impl Fn(&str) -> bool) -> Option<Name> {
    let own = |node: &&&Node<'_>| {
        let title = &node.entry.title;
        (node.entry.depth == depth || node.holds == 0) && !around(title) && !is_book(title)
    };
    let mut own = nodes.iter().filter(own);
    let only = own.next().filter(|_| own.next().is_none())?;
    Some(Name {
        title: only.entry.title.clone(),
        part: only.above.map(str::to_owned),
    })
}

impl<'a> Names<'a> {
    pub fn of(contents: Option<&'a Contents>, book: &str) -> Self {
        let Some(contents) = contents else {
            return Self::default();
        };
        let nodes = nodes(contents);
        let depth = chapters_at(&nodes);
        let mut shown: Vec<&Node<'_>> = nodes.iter().filter(|node| node.entry.depth <= depth).collect();
        shown.sort_by_key(|node| node.at);
        let book = words(book);
        let is_book = |title: &str| book.starts_with(&words(title));
        let mut every: Vec<Name> = Vec::new();
        let mut divisions = Vec::new();
        for same in shown.chunk_by(|a, b| a.at == b.at) {
            let Some(first) = same.first() else {
                continue;
            };
            let name = named(same, depth, |title| every.is_empty() && is_book(title));
            let chapter = name.as_ref().map(|_| Chapter {
                number: int(every.len() + 1),
                title: None,
            });
            divisions.push(Division {
                at: first.at,
                title: name.as_ref().map_or(&first.entry.title, |name| &name.title).clone(),
                listed: name.is_some(),
                chapter,
            });
            every.extend(name);
        }
        let parts: HashSet<&Option<String>> = every
            .iter()
            .map(|name| &name.part)
            .filter(|part| part.is_some())
            .collect();
        if parts.len() < 2 {
            for name in &mut every {
                name.part = None;
            }
        }
        let contents = Some(contents);
        Self {
            places: Numbers { contents, divisions },
            every,
        }
    }

    pub(in crate::rules) fn name(&self, chapter: i32) -> Option<&Name> {
        self.every.get(usize::try_from(chapter).ok()?.checked_sub(1)?)
    }
}
