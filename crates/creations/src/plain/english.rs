use wordperch_creations_api::format::{Place, Source};

use super::phrase::{Much, Phrase, Tongue};

pub(super) struct English;

const FEW: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
];

impl Tongue for English {
    fn phrase(&self, phrase: Phrase) -> &'static str {
        match phrase {
            Phrase::Timed => "{} it {}.",
            Phrase::Happened => "{}, it {}.",
            Phrase::EveryDay => "every day at {}",
            Phrase::EveryWeek => "every {} at {}",
            Phrase::BookFinished => "when you finish a book",
            Phrase::ChapterFinished => "when you finish a chapter",
            Phrase::ChapterFinishedOf => "when you finish a chapter of {}",
            Phrase::Highlighted => "when you highlight something",
            Phrase::NoteWritten => "when you write a note",
            Phrase::QuizFinished => "when you finish a quiz",
            Phrase::BookAdded => "when a book is added",
            Phrase::WordLookedUp => "when you look up a word",
            Phrase::Tapped => "when you tap {}",
            Phrase::AlsoTap => " You can also tap {}.",
            Phrase::BySameAuthorAs => " by the same author as {}",
            Phrase::WithSameAs => " with the same {} as {}",
            Phrase::OneOfBooks => "one",
            Phrase::FromShelf => " from {}",
            Phrase::And => " and ",
            Phrase::CommaAnd => ", and ",
            Phrase::Named => "“{}”",
            Phrase::Picks => "picks {}",
            Phrase::Never => ", never the same one twice",
            Phrase::LeavesOut => "leaves out the ones in {}",
            Phrase::KeepsThoseIn => "keeps those with the same {} as {}",
            Phrase::PutsTogether => "puts the same ones together",
            Phrase::AsksAboutIt => "asks your AI about it, “{}”",
            Phrase::AsksAboutSoFar => "asks your AI about what you've read so far, “{}”",
            Phrase::AsksAbout => "asks your AI “{}”",
            Phrase::ReadsIt => "reads that chapter",
            Phrase::ReadsSoFar => "reads what you've read so far",
            Phrase::LooksThrough => "looks through {}",
            Phrase::LooksAtIt => "looks at that book",
            Phrase::AddsIt => "goes into {}",
            Phrase::AddsThem => "keeps them in {}",
            Phrase::AddsAnswers => "adds the answers to {}",
            Phrase::AsksYou => "asks you for {}",
            Phrase::Updates => "updates {}",
            Phrase::ComesBackIn => "comes back in {}",
            Phrase::ComesBackLater => "waits longer before it comes back",
            Phrase::Messages => "sends you a message",
            Phrase::Joins => "joins {} into that one",
            Phrase::Sends => "sends what you wrote to {}",
            Phrase::YouSee => "{}, you see {}.",
            Phrase::YouCanTap => "{}, you can tap {}.",
            Phrase::Latest => "the latest one",
            Phrase::LatestFew => "the last {}",
            Phrase::Picked => "the ones it picked",
            Phrase::UpToFrom => "up to {}{} from {}",
            Phrase::InThisBook => "{} in it, as far as you've read",
            Phrase::SideBySide => "{}, side by side",
            Phrase::YourBooks => "your books",
            Phrase::BooksOn => "the books on {}",
            Phrase::NotStarted => " you haven't started",
            Phrase::Reading => " you're reading",
            Phrase::Finished => " you've finished",
            Phrase::NotFinished => " you haven't finished",
            Phrase::Due => " that are due",
            Phrase::FinishedLast => " you finished in the last {}",
            Phrase::FinishedBefore => " you finished more than {} ago",
            Phrase::AddedLast => " added in the last {}",
            Phrase::AddedBefore => " added more than {} ago",
            Phrase::Long => " at most {} long",
            Phrase::PercentRead => " at least {}% through",
            Phrase::WithSame => " with the same {}",
            Phrase::Is => " with {} “{}”",
            Phrase::IsNot => " without {} “{}”",
            Phrase::AtLeast => " with at least {} {}",
            Phrase::AtMost => " with at most {} {}",
            Phrase::Today => "today",
            Phrase::AsksOnce => "It asks your AI once each time.",
            Phrase::AsksTwice => "It asks your AI twice each time: once to find them, once to check.",
        }
    }

    fn place(&self, place: Place) -> &'static str {
        match place {
            Place::Home => "on Home",
            Place::Page => "on its page",
            Place::BookPage => "on a book's page",
            Place::ChapterEnd => "at the end of a chapter",
            Place::TvPause => "on the TV when you pause",
        }
    }

    fn things(&self, source: &Source, much: Much) -> &'static str {
        match (source, much) {
            (Source::Books, Much::All) => "the books",
            (Source::Books, Much::Your) => "your books",
            (Source::Books, Much::UpTo) => "up to {} books",
            (Source::Books, Much::Of) => "{} of your books",
            (Source::Highlights, Much::All | Much::Your) => "your highlights",
            (Source::Highlights, Much::UpTo) => "up to {} highlights",
            (Source::Highlights, Much::Of) => "{} of your highlights",
            (Source::Notes, Much::All | Much::Your) => "your notes",
            (Source::Notes, Much::UpTo) => "up to {} notes",
            (Source::Notes, Much::Of) => "{} of your notes",
            (Source::Words, Much::All | Much::Your) => "the words you've looked up",
            (Source::Words, Much::UpTo) => "up to {} words you've looked up",
            (Source::Words, Much::Of) => "{} of the words you've looked up",
            (Source::Chapters, Much::All | Much::Your) => "the chapters you've read",
            (Source::Chapters, Much::UpTo) => "up to {} chapters you've read",
            (Source::Chapters, Much::Of) => "{} of the chapters you've read",
            (Source::People, Much::All | Much::Your) => "the people",
            (Source::People, Much::UpTo) => "up to {} people",
            (Source::People, Much::Of) => "{} of the people",
            (Source::Places, Much::All | Much::Your) => "the places",
            (Source::Places, Much::UpTo) => "up to {} places",
            (Source::Places, Much::Of) => "{} of the places",
            (Source::Passages | Source::List(_), Much::All | Much::Your) => "what you've read",
            (Source::Passages | Source::List(_), Much::UpTo) => "up to {} passages",
            (Source::Passages | Source::List(_), Much::Of) => "{} of the passages you've read",
        }
    }

    fn few(&self, count: i64, _: Option<&Source>) -> String {
        let word = usize::try_from(count - 1).ok().and_then(|index| FEW.get(index));
        word.map_or_else(|| count.to_string(), |word| (*word).to_owned())
    }

    fn next(&self, count: i64) -> String {
        format!("the next {}", self.few(count, None))
    }

    fn minutes(&self, minutes: i64) -> String {
        match (minutes / 60, minutes % 60) {
            (0, minutes) => format!("{minutes} minutes"),
            (1, 0) => "an hour".to_owned(),
            (hours, 0) => format!("{hours} hours"),
            (hours, minutes) => format!("{hours} h {minutes} min"),
        }
    }

    fn days(&self, days: u64, last: bool) -> String {
        let one = |word: &str, article: &str| {
            if last {
                word.to_owned()
            } else {
                format!("{article} {word}")
            }
        };
        match days {
            1 => one("day", "a"),
            7 => one("week", "a"),
            30 => one("month", "a"),
            90 => "three months".to_owned(),
            180 => "six months".to_owned(),
            365 => one("year", "a"),
            days => format!("{days} days"),
        }
    }

    fn weekday(&self, day: &str) -> String {
        let mut letters = day.chars();
        letters
            .next()
            .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
    }

    fn clock(&self, hour: u8, minute: u8) -> String {
        if minute == 0 && hour.is_multiple_of(12) {
            return if hour == 0 { "midnight" } else { "noon" }.to_owned();
        }
        let half = if hour < 12 { "am" } else { "pm" };
        let hour = if hour.is_multiple_of(12) { 12 } else { hour % 12 };
        if minute == 0 {
            format!("{hour} {half}")
        } else {
            format!("{hour}:{minute:02} {half}")
        }
    }

    fn field(&self, field: &str) -> String {
        field.trim_end_matches("-key").replace('-', " ")
    }
}
