use wordperch_creations_api::format::{Place, Source};
use wordperch_creations_api::run::{Said, Sentence};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phrase {
    Timed,
    Happened,
    Every,
    BookFinished,
    ChapterFinished,
    ChapterFinishedOf,
    Highlighted,
    NoteWritten,
    QuizFinished,
    BookAdded,
    WordLookedUp,
    Tapped,
    BySameAuthorAs,
    WithSameAs,
    OneOfBooks,
    FromShelf,
    And,
    CommaAnd,
    Named,
    Picks,
    Never,
    LeavesOut,
    KeepsThoseIn,
    PutsTogether,
    AsksAboutIt,
    AsksAboutSoFar,
    AsksAbout,
    ReadsIt,
    ReadsSoFar,
    LooksThrough,
    LooksAtIt,
    AddsIt,
    AddsThem,
    Writes,
    AddsAnswers,
    AsksYou,
    Updates,
    ComesBackIn,
    ComesBackLater,
    Messages,
    Joins,
    Sends,
    YouSee,
    YouCanTap,
    Latest,
    LatestFew,
    Picked,
    UpToFrom,
    InThisBook,
    SideBySide,
    YourBooks,
    BooksOn,
    NotStarted,
    Reading,
    Finished,
    NotFinished,
    Due,
    FinishedLast,
    FinishedBefore,
    AddedLast,
    AddedBefore,
    Long,
    PercentRead,
    WithSame,
    Is,
    IsNot,
    AtLeast,
    AtMost,
    Today,
    AsksOnce,
    AsksTwice,
    Which,
    WhichNow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Much {
    All,
    Your,
    UpTo,
    Of,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Title {
    EachDay,
    Day,
    Clock,
    Count,
    Most,
    Length,
    Percent,
    Days,
}

pub(crate) trait Tongue {
    fn title(&self, title: Title) -> &'static str;

    fn phrase(&self, phrase: Phrase) -> &'static str;

    fn place(&self, place: Place) -> &'static str;

    fn things(&self, source: &Source, much: Much) -> &'static str;

    fn few(&self, count: i64, source: Option<&Source>) -> String;

    fn next(&self, count: i64) -> String;

    fn lines(&self, count: i64) -> &'static str;

    fn minutes(&self, minutes: i64) -> String;

    fn days(&self, days: u64, last: bool) -> String;

    fn weekday(&self, day: &str) -> String;

    fn clock(&self, hour: u8, minute: u8) -> String;

    fn field(&self, field: &str) -> String;

    fn every_day(&self) -> &'static str;

    fn roughly(&self, minutes: i64) -> String;

    fn date(&self, day: i64, today: i64) -> String;

    fn dated(&self, day: i64) -> String;

    fn yes_no(&self, yes: bool) -> &'static str;
}

pub(super) fn said(words: impl Into<String>) -> Sentence {
    vec![Said {
        words: words.into(),
        change: None,
    }]
}

pub(super) fn turn(words: impl Into<String>, change: impl Into<String>) -> Sentence {
    vec![Said {
        words: words.into(),
        change: Some(change.into()),
    }]
}

pub(super) fn add(all: &mut Sentence, more: Sentence) {
    for piece in more {
        match all.last_mut() {
            Some(last) if last.change.is_none() && piece.change.is_none() => last.words.push_str(&piece.words),
            Some(_) | None if piece.words.is_empty() => {}
            Some(_) | None => all.push(piece),
        }
    }
}

pub(super) fn fill(pattern: &str, slots: &[&Sentence]) -> Sentence {
    let mut pieces = pattern.split('{');
    let mut all = said(pieces.next().unwrap_or_default());
    for (next, piece) in pieces.enumerate() {
        let (slot, rest) = piece.split_once('}').unwrap_or(("", piece));
        if let Some(slot) = slots.get(slot.parse().unwrap_or(next)) {
            add(&mut all, (*slot).clone());
        }
        add(&mut all, said(rest));
    }
    all
}

pub(super) fn capital(mut sentence: Sentence) -> Sentence {
    if let Some(first) = sentence.first_mut() {
        let mut letters = first.words.chars();
        first.words = letters
            .next()
            .map_or_else(String::new, |letter| letter.to_uppercase().chain(letters).collect());
    }
    sentence
}

pub(super) fn has_comma(sentence: &Sentence) -> bool {
    sentence.iter().any(|piece| piece.words.contains(','))
}
