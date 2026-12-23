mod phrases;
mod words;

#[cfg(test)]
mod tests;

use phrases::Says;
use words::{Word, clauses, number, ordinal, plain};

pub(super) use words::heading_number;

const MOST_PASSAGES: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chapter {
    Numbered(u32),
    Next,
    Previous,
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Note,
    Bookmark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Pause,
    Continue,
    Back { passages: u32, bare: bool },
    Forward { passages: u32 },
    Chapter(Chapter),
    Return,
    Bookmark,
    Note(String),
    Undo(Option<Kept>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unclear {
    Action,
    Back,
    Chapter,
    Passage,
    Words,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Clearly { command: Command, plays: bool },
    Unclearly(Unclear),
    Declined,
}

impl Command {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Continue => "continue",
            Self::Back { .. } => "back",
            Self::Forward { .. } => "forward",
            Self::Chapter(_) => "chapter",
            Self::Return => "return",
            Self::Bookmark => "bookmark",
            Self::Note(_) => "note",
            Self::Undo(_) => "undo",
        }
    }

    pub fn agrees(&self, proposed: &str) -> bool {
        self.name() == proposed
            || match self {
                Self::Return => matches!(proposed, "back" | "undo"),
                Self::Chapter(_) => matches!(proposed, "back" | "forward"),
                Self::Undo(_) => proposed == "return",
                Self::Pause
                | Self::Continue
                | Self::Back { .. }
                | Self::Forward { .. }
                | Self::Bookmark
                | Self::Note(_) => false,
            }
    }

    pub const fn moves(&self) -> bool {
        matches!(
            self,
            Self::Back { .. } | Self::Forward { .. } | Self::Chapter(_) | Self::Return
        )
    }
}

pub fn read(line: &str, proposed: &str) -> Asked {
    let words = clauses(line);
    let words = plain(&words);
    if let Some(body) = noted(line, words) {
        return if body.is_empty() {
            Asked::Unclearly(Unclear::Words)
        } else {
            clearly(Command::Note(body), false)
        };
    }
    if unfinished(line) {
        return Asked::Unclearly(Unclear::Action);
    }
    if let Some(command) = whole(words) {
        return clearly(command, false);
    }
    if let Some(command) = phrases::before_playing(words).and_then(|rest| whole(plain(rest)))
        && command.moves()
    {
        return clearly(command, true);
    }
    if words.iter().any(|word| phrases::REFUSING.contains(&word.text.as_str())) {
        return Asked::Declined;
    }
    Asked::Unclearly(match proposed {
        "chapter" => Unclear::Chapter,
        "bookmark" | "note" => Unclear::Passage,
        _ => Unclear::Action,
    })
}

pub fn agreed(line: &str) -> Option<bool> {
    let mut said = clauses(line);
    said.retain(|word| word.text != "please");
    answered(&said).or_else(|| answered(plain(&said)))
}

fn answered(words: &[Word]) -> Option<bool> {
    let is = |list: &[&str]| list.iter().any(|pattern| fits(pattern, words).is_some());
    if is(phrases::REFUSED) {
        Some(false)
    } else if is(phrases::AGREED) {
        Some(true)
    } else {
        None
    }
}

const fn clearly(command: Command, plays: bool) -> Asked {
    Asked::Clearly { command, plays }
}

fn unfinished(line: &str) -> bool {
    let line = line.trim_end();
    ["-", "–", "—", "…", "..."].iter().any(|mark| line.ends_with(mark))
}

fn noted(line: &str, words: &[Word]) -> Option<String> {
    let longest = |heads: &[&str]| heads.iter().filter_map(|head| begins(head, words)).max();
    let after = |head: usize| line.get(words.get(head.checked_sub(1)?)?.end..);
    let introduced = |rest: &&str| rest.trim_start().is_empty() || rest.starts_with([':', ',', '.']);
    let rest = longest(phrases::NOTES)
        .and_then(after)
        .or_else(|| longest(phrases::BARE_NOTES).and_then(after).filter(introduced))?;
    let body = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | ',' | '.' | '-' | '–' | '—'));
    let said = body.chars().any(char::is_alphanumeric);
    Some(if said {
        body.trim_end().to_owned()
    } else {
        String::new()
    })
}

fn whole(words: &[Word]) -> Option<Command> {
    phrases::ALL.iter().find_map(|phrase| {
        let said = fits(phrase.pattern, words)?.number;
        match phrase.says {
            Says::Pause => Some(Command::Pause),
            Says::Continue => Some(Command::Continue),
            Says::Back => passages(said, |passages| Command::Back { passages, bare: false }),
            Says::BareBack => Some(Command::Back {
                passages: 1,
                bare: true,
            }),
            Says::Forward => passages(said, |passages| Command::Forward { passages }),
            Says::Numbered => said.filter(|n| *n > 0).map(|n| Command::Chapter(Chapter::Numbered(n))),
            Says::NextChapter => Some(Command::Chapter(Chapter::Next)),
            Says::PreviousChapter => Some(Command::Chapter(Chapter::Previous)),
            Says::ChapterStart => Some(Command::Chapter(Chapter::Start)),
            Says::Return => Some(Command::Return),
            Says::Bookmark => Some(Command::Bookmark),
            Says::Undo => Some(Command::Undo(None)),
            Says::UndoNote => Some(Command::Undo(Some(Kept::Note))),
            Says::UndoBookmark => Some(Command::Undo(Some(Kept::Bookmark))),
        }
    })
}

fn passages(said: Option<u32>, command: impl Fn(u32) -> Command) -> Option<Command> {
    let passages = said.unwrap_or(1);
    (1..=MOST_PASSAGES).contains(&passages).then(|| command(passages))
}

#[derive(Debug, Clone, Copy)]
struct Fit {
    number: Option<u32>,
    left: usize,
}

fn fits(pattern: &str, words: &[Word]) -> Option<Fit> {
    let pieces: Vec<&str> = pattern.split(' ').collect();
    follow(&pieces, words, true)
}

fn begins(pattern: &str, words: &[Word]) -> Option<usize> {
    let pieces: Vec<&str> = pattern.split(' ').collect();
    follow(&pieces, words, false).map(|fit| words.len().saturating_sub(fit.left))
}

fn follow(pieces: &[&str], words: &[Word], whole: bool) -> Option<Fit> {
    let Some((piece, pieces_left)) = pieces.split_first() else {
        let left = words.len();
        return (!whole || left == 0).then_some(Fit { number: None, left });
    };
    let slot = match *piece {
        "#" => Some(number(words)?),
        "@" => Some(ordinal(words)?),
        _ => None,
    };
    if let Some((said, used)) = slot {
        let rest = follow(pieces_left, words.get(used..)?, whole)?;
        return Some(Fit {
            number: Some(said),
            left: rest.left,
        });
    }
    let (choices, optional) = piece.strip_suffix('?').map_or((*piece, false), |piece| (piece, true));
    let taken = words
        .split_first()
        .filter(|(word, _)| choices.split('|').any(|choice| choice == word.text))
        .and_then(|(_, words_left)| follow(pieces_left, words_left, whole));
    let skipped = || optional.then(|| follow(pieces_left, words, whole)).flatten();
    taken.or_else(skipped)
}
