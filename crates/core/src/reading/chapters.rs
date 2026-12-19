use super::{ConfirmedRange, Failure, at, is_blank, length, units};

pub const COMPLETION_MODES: [&str; 4] = ["page", "focus", "listen", "tv"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterSection {
    pub href: String,
    pub text: String,
    pub end: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedChapter {
    pub href: String,
    pub at: i64,
    pub mode: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditionKind<'a> {
    Text,
    Comic { place: Option<&'a str> },
}

pub fn read_through(section: &ChapterSection, ranges: &[ConfirmedRange]) -> bool {
    let Some(end) = section.end.filter(|end| *end > 0) else {
        return false;
    };
    let prefix = ranges
        .iter()
        .filter(|r| r.href == section.href && r.start == 0)
        .map(|r| r.end)
        .max()
        .unwrap_or(0);
    if prefix >= end {
        return true;
    }
    if prefix <= 0 {
        return false;
    }
    let text = units(&section.text);
    let len = length(&text);
    is_blank(text.get(at(prefix.min(len))..at(end.min(len))).unwrap_or_default())
}

pub fn completed_chapters(
    sections: &[ChapterSection],
    ranges: &[ConfirmedRange],
    recorded: &[CompletedChapter],
) -> Vec<CompletedChapter> {
    sections
        .iter()
        .filter_map(|section| {
            if let Some(done) = recorded.iter().find(|c| c.href == section.href) {
                return Some(done.clone());
            }
            let last = section.end.filter(|end| *end > 0)?;
            let covered = ranges
                .iter()
                .any(|r| r.href == section.href && r.start == 0 && (r.end >= last || read_through(section, ranges)));
            covered.then(|| CompletedChapter {
                href: section.href.clone(),
                at: 0,
                mode: "coverage".into(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub changed: Option<CompletedChapter>,
    pub chapters: Vec<CompletedChapter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterProgress<'a> {
    pub sections: &'a [ChapterSection],
    pub ranges: &'a [ConfirmedRange],
    pub recorded: &'a [CompletedChapter],
}

pub fn complete_chapter(
    progress: ChapterProgress<'_>,
    kind: EditionKind<'_>,
    href: &str,
    mode: &str,
    now: i64,
) -> Result<Completion, Failure> {
    let ChapterProgress {
        sections,
        ranges,
        recorded,
    } = progress;
    let href_length = href.encode_utf16().count();
    if !COMPLETION_MODES.contains(&mode) || !(1..=1024).contains(&href_length) {
        return Err(Failure("invalid_completion"));
    }
    let section = sections
        .iter()
        .find(|s| s.href == href)
        .ok_or(Failure("invalid_anchor"))?;
    let finished = match kind {
        EditionKind::Comic { place } => sections.last().is_some_and(|last| last.href == href) && place == Some(href),
        EditionKind::Text => read_through(section, ranges),
    };
    if !finished {
        return Err(Failure("chapter_not_read"));
    }
    let completion = CompletedChapter {
        href: href.to_owned(),
        at: now,
        mode: mode.to_owned(),
    };
    let mut after = recorded.to_vec();
    let changed = match after.iter_mut().find(|c| c.href == href) {
        Some(existing) if existing.mode != "coverage" => None,
        Some(existing) => {
            *existing = completion.clone();
            Some(completion)
        }
        None => {
            after.push(completion.clone());
            Some(completion)
        }
    };
    Ok(Completion {
        changed,
        chapters: completed_chapters(sections, ranges, &after),
    })
}
