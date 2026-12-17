//! Chapters the reader completed (`reading/ChapterCompletion.kt`, #181). A chapter must have been read through first:
//! confirmed reading from its first character to its last, so a seek or a jump from Contents never completes one. A
//! chapter read through without the step counts as completed too. A comic issue completes at its last page. Pinned by
//! `tests/fixtures/reading-rules/chapters.json`.

use super::{ConfirmedRange, Failure, at, is_blank, length, units};

/// The ways a chapter is completed; `coverage` marks one read through without the step.
pub const COMPLETION_MODES: [&str; 4] = ["page", "focus", "listen", "tv"];

/// One section of an edition, in reading order (`reading_resource` by rowid), with where its reading blocks end
/// (`MAX(end_utf16)`; `None` when it has no blocks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterSection {
    pub href: String,
    pub text: String,
    pub end: Option<i32>,
}

/// A completed chapter (`CompletedChapter`, a `reader_chapter_completion` row): when, in Unix seconds, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedChapter {
    pub href: String,
    pub at: i64,
    pub mode: String,
}

/// What kind of edition the chapter is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditionKind<'a> {
    /// Text, completed when read through.
    Text,
    /// A comic issue (`wp-comic-1`), one chapter, completed at its last page while the reader's saved place
    /// (`place`: its section) is on that page.
    Comic { place: Option<&'a str> },
}

/// `readThrough`: whether the reader's confirmed reading covers `section` from its start to the end of its blocks,
/// ignoring trailing blank text. A section without text never is.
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
    is_blank(&text[at(prefix.min(len))..at(end.min(len))])
}

/// `completedChapters`: in reading order, the recorded completions and every other section read through (as
/// `coverage`, at 0). Recorded ones for sections the edition hasn't are left out.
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

/// What completing a chapter does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    /// The row upserted into `reader_chapter_completion`, when it changed: a new completion or one only counted by
    /// coverage. `None` keeps the first completion; only a change emits `chapter.completed`.
    pub changed: Option<CompletedChapter>,
    /// The chapters completed afterwards, as [`completed_chapters`] lists them.
    pub chapters: Vec<CompletedChapter>,
}

/// `completeChapter`: records `href` as completed in `mode` at `now`. Refused `invalid_completion` for another mode or
/// an href that is empty or over 1024 UTF-16 units, `invalid_anchor` for a section the edition hasn't, and
/// `chapter_not_read` until it is read through (or, in a comic, the place is on its last page).
pub fn complete_chapter(
    sections: &[ChapterSection],
    ranges: &[ConfirmedRange],
    recorded: &[CompletedChapter],
    kind: EditionKind<'_>,
    href: &str,
    mode: &str,
    now: i64,
) -> Result<Completion, Failure> {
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
