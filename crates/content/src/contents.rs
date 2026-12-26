mod title;

use serde::{Deserialize, Serialize};

pub use title::MAX_TITLE;

pub const VERSION: u32 = 1;
pub const MAX_ENTRIES: usize = 2048;
pub const MAX_DEPTH: u8 = 2;
const OPENING: usize = 256;
const REPEATED: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub depth: u8,
    pub href: String,
    pub offset: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contents {
    sections: Vec<String>,
    entries: Vec<Entry>,
    names: Vec<(usize, usize)>,
    order: Vec<(usize, usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMark {
    pub title: String,
    pub parent: Option<usize>,
    pub page: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Heading {
    pub title: String,
    pub parent: Option<usize>,
    pub place: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shared {
    Deepest,
    First,
}

impl Contents {
    pub(crate) fn new(sections: Vec<String>, mut headings: Vec<Heading>, shared: Shared) -> Self {
        headings.truncate(MAX_ENTRIES);
        place_parents(&mut headings);
        let mut entries: Vec<(usize, Entry)> = Vec::with_capacity(headings.len());
        let mut depths: Vec<(u8, bool)> = Vec::with_capacity(headings.len());
        for heading in &headings {
            let depth = heading
                .parent
                .and_then(|p| depths.get(p))
                .map_or(0, |&(depth, kept)| depth.saturating_add(u8::from(kept)));
            let placed = heading
                .place
                .and_then(|(section, offset)| Some((section, sections.get(section)?, offset)));
            let named = placed.and_then(|(section, href, offset)| {
                let title = title::clean(&heading.title).filter(|t| !title::is_file_name(t, href))?;
                Some((
                    section,
                    Entry {
                        title,
                        depth,
                        href: href.clone(),
                        offset,
                    },
                ))
            });
            depths.push((depth, named.is_some()));
            entries.extend(named);
        }
        drop_repeated(&mut entries);
        let shallowest = entries.iter().map(|(_, e)| e.depth).min().unwrap_or(0);
        for (_, entry) in &mut entries {
            entry.depth = (entry.depth - shallowest).min(MAX_DEPTH);
        }
        let mut order: Vec<(usize, usize, usize)> = entries
            .iter()
            .enumerate()
            .map(|(at, (section, entry))| (*section, entry.offset, at))
            .collect();
        order.sort_unstable();
        Self {
            names: names(&order, &entries, shared),
            entries: entries.into_iter().map(|(_, entry)| entry).collect(),
            order,
            sections,
        }
    }

    pub fn paged(places: &[(String, usize)], marks: Vec<PageMark>) -> Self {
        let mut sections: Vec<String> = Vec::new();
        let mut at = Vec::with_capacity(places.len());
        for (href, offset) in places {
            if sections.last() != Some(href) {
                sections.push(href.clone());
            }
            at.push((sections.len() - 1, *offset));
        }
        let headings = marks
            .into_iter()
            .map(|mark| Heading {
                title: mark.title,
                parent: mark.parent,
                place: mark.page.and_then(|page| at.get(page).copied()),
            })
            .collect();
        Self::new(sections, headings, Shared::First)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn sections(&self) -> &[String] {
        &self.sections
    }

    pub fn section(&self, href: &str) -> Option<usize> {
        self.sections.iter().position(|s| s == href)
    }

    pub fn name_of(&self, href: &str) -> Option<&Entry> {
        let section = self.section(href)?;
        let found = self.names.binary_search_by_key(&section, |&(s, _)| s).ok()?;
        self.entries.get(self.names.get(found)?.1)
    }

    pub fn at(&self, href: &str, offset: usize) -> Option<&Entry> {
        let section = self.section(href)?;
        let after = self.order.partition_point(|&(s, o, _)| (s, o) <= (section, offset));
        self.entries.get(self.order.get(after.checked_sub(1)?)?.2)
    }
}

fn place_parents(headings: &mut [Heading]) {
    let mut first: Vec<Option<(usize, usize)>> = vec![None; headings.len()];
    for at in (0..headings.len()).rev() {
        let Some(heading) = headings.get_mut(at) else {
            continue;
        };
        heading.place = heading.place.or_else(|| first.get(at).copied().flatten());
        if let Some(place) = heading.place
            && let Some(slot) = heading.parent.and_then(|p| first.get_mut(p))
        {
            *slot = Some(place);
        }
    }
}

fn drop_repeated(entries: &mut Vec<(usize, Entry)>) {
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for (_, entry) in entries.iter() {
        *counts.entry(entry.title.to_lowercase()).or_insert(0) += 1;
    }
    let total = entries.len();
    entries.retain(|(_, entry)| {
        let count = counts.get(&entry.title.to_lowercase()).copied().unwrap_or(0);
        count < REPEATED || count * 2 <= total
    });
}

fn names(order: &[(usize, usize, usize)], entries: &[(usize, Entry)], shared: Shared) -> Vec<(usize, usize)> {
    let mut names = Vec::new();
    for same in order.chunk_by(|a, b| a.0 == b.0) {
        let Some(&(section, offset, first)) = same.first() else {
            continue;
        };
        if offset > OPENING {
            continue;
        }
        let depth = |at: usize| entries.get(at).map_or(0, |(_, e)| e.depth);
        let mut chosen = first;
        for &(_, o, at) in same.iter().skip(1) {
            if shared == Shared::Deepest && o == offset && depth(at) > depth(chosen) {
                chosen = at;
            }
        }
        names.push((section, chosen));
    }
    names
}

#[cfg(test)]
mod tests;
