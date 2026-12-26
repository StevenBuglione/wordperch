use std::collections::BTreeMap;

use wordperch_creations_api::format::{
    ChoiceKind, Creation, Deed, Does, How, Look, Piece, Place, Point, Rule, Show, Source, Start, Test, When, Work,
};
use wordperch_creations_api::run::{Plain, Said, Sentence};

struct Words<'a> {
    creation: &'a Creation,
    chosen: &'a BTreeMap<String, String>,
    said: Sentence,
}

pub(crate) fn minutes(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} minutes"),
        (1, 0) => "an hour".to_owned(),
        (hours, 0) => format!("{hours} hours"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

fn clock(at: &str) -> String {
    let (hour, minute) = at.split_once(':').unwrap_or((at, "00"));
    let hour: u8 = hour.parse().unwrap_or(0);
    let half = if hour < 12 { "am" } else { "pm" };
    let hour = if hour % 12 == 0 { 12 } else { hour % 12 };
    if minute == "00" {
        format!("{hour} {half}")
    } else {
        format!("{hour}:{minute} {half}")
    }
}

fn few(count: i64) -> String {
    match count {
        1 => "one".to_owned(),
        2 => "two".to_owned(),
        3 => "three".to_owned(),
        count => count.to_string(),
    }
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn happening(kind: &str) -> &'static str {
    match kind {
        "book.finished" => "when you finish a book",
        "chapter.completed" => "when you finish a chapter",
        "highlight.created" => "when you highlight something",
        "note.created" => "when you write a note",
        "quiz.completed" => "when you finish a quiz",
        "book.added" => "when a book is added",
        _ => "when you look up a word",
    }
}

impl Words<'_> {
    fn say(&mut self, words: &str) {
        match self.said.last_mut() {
            Some(last) if last.change.is_none() => last.words.push_str(words),
            Some(_) | None => self.said.push(Said {
                words: words.to_owned(),
                change: None,
            }),
        }
    }

    fn turn(&mut self, words: String, change: String) {
        self.said.push(Said {
            words,
            change: Some(change),
        });
    }

    fn open(&self, id: &str) -> bool {
        self.creation.choice(id).is_some_and(|choice| choice.optional) && !self.chosen.contains_key(id)
    }

    fn choice(&mut self, id: &str) {
        let Some(choice) = self.creation.choice(id) else {
            return;
        };
        let words = self
            .chosen
            .get(id)
            .cloned()
            .unwrap_or_else(|| match (&choice.start, choice.kind) {
                (Some(Start::Number(number)), ChoiceKind::Minutes) => minutes(*number),
                (Some(Start::Number(number)), _) => few(*number),
                (Some(Start::Word(word)), _) => capital(word),
                (None, _) if choice.optional => "all your books".to_owned(),
                (None, _) => format!("{}?", choice.label),
            });
        self.turn(words, format!("choices.{id}"));
    }

    fn point(&mut self, point: &Point, place: &str) {
        match point {
            Point::Choice(id) => self.choice(id),
            Point::Number(number) => self.turn(few(*number), place.to_owned()),
            Point::Words(pieces) => {
                for piece in pieces {
                    match piece {
                        Piece::Said(said) => self.say(said),
                        Piece::Slot(_) => self.say("…"),
                    }
                }
            }
            Point::Today => self.say("today"),
            Point::YesNo(yes) => self.say(if *yes { "yes" } else { "no" }),
            Point::Event(_) | Point::Row(_) | Point::Typed(_) | Point::Value(_) | Point::OpenBook => {
                self.say("the same");
            }
            Point::DaysFromToday(_) => self.say("a later day"),
        }
    }

    fn start(&mut self, words: &str, first: bool) {
        self.say(&if first { capital(words) } else { words.to_owned() });
    }

    fn when(&mut self, when: &When, place: &str, first: bool) {
        match when {
            When::Time { day, at, .. } => {
                self.start("every ", first);
                match day {
                    Some(Point::Choice(id)) => self.choice(id),
                    Some(Point::Words(pieces)) => {
                        let day = pieces.first().map_or("", |piece| match piece {
                            Piece::Said(day) => day.as_str(),
                            Piece::Slot(_) => "",
                        });
                        self.turn(capital(day), format!("{place}.time.day"));
                    }
                    Some(_) | None => self.say("day"),
                }
                self.say(" at ");
                self.turn(clock(at), format!("{place}.time.at"));
            }
            When::Event { kind, book } => {
                self.start(happening(kind), first);
                if let Some(id) = book {
                    self.say(" of ");
                    self.choice(id);
                }
            }
            When::Press { label, .. } => self.start(&format!("when you tap “{label}”"), first),
        }
    }

    fn known(&mut self, test: &Test, place: &str) -> bool {
        let literal = if let Point::Words(pieces) = &test.value
            && let Some(Piece::Said(said)) = pieces.first()
        {
            Some(said.as_str())
        } else {
            None
        };
        let whole = match (test.field.as_str(), test.how, literal) {
            ("state", How::Is, Some("not-started")) => " you haven't started",
            ("state", How::Is, Some("reading")) => " you are reading",
            ("state", How::Is, Some("finished")) => " you have finished",
            ("state", How::IsNot, Some("finished")) => " you haven't finished",
            ("due", How::AtMost, _) => " that are due",
            _ => "",
        };
        if !whole.is_empty() {
            self.say(whole);
            return true;
        }
        let Point::DaysFromToday(days) = &test.value else {
            return false;
        };
        let Point::Number(days) = days.as_ref() else {
            return false;
        };
        let recent = test.how == How::AtLeast;
        let when = if recent { "in the last" } else { "more than" };
        self.say(&format!(" {} {when} ", test.field.replace('-', " ")));
        self.turn(format!("{} days", days.unsigned_abs()), place.to_owned());
        if !recent {
            self.say(" ago");
        }
        true
    }

    fn test(&mut self, test: &Test, place: &str) {
        if self.known(test, place) {
            return;
        }
        let field = test.field.trim_end_matches("-key").replace('-', " ");
        if matches!(test.value, Point::Row(_) | Point::Event(_) | Point::Typed(_)) && test.how == How::Is {
            return self.say(&format!(" with the same {field}"));
        }
        match (field.as_str(), test.how) {
            ("minutes", How::AtMost) => self.say(" that take at most "),
            ("percent", How::AtLeast) => {
                self.say(" that are at least ");
                self.point(&test.value, place);
                return self.say("% read");
            }
            (field, how) => {
                let how = match how {
                    How::Is => "is",
                    How::IsNot => "isn't",
                    How::AtLeast => "is at least",
                    How::AtMost => "is at most",
                };
                self.say(&format!(" whose {field} {how} "));
            }
        }
        self.point(&test.value, place);
    }

    fn list(&mut self, id: &str) {
        let label = self.creation.list(id).map_or_default(|list| list.label.clone());
        self.say(&format!("“{label}”"));
    }

    fn look(&mut self, look: &Look, place: &str) {
        let mut tests = look.tests.iter();
        if tests.any(|test| test.field == "book" && matches!(test.value, Point::Event(_))) {
            return self.say("looks at that book");
        }
        match look.from {
            Source::Chapters => self.say("looks at the chapters you have read"),
            Source::Passages if look.chapter.is_some() => self.say("reads that chapter"),
            Source::Passages => self.say("reads what you have read so far"),
            Source::List(_) => {
                self.say("looks in ");
                self.things(look, "", place);
            }
            Source::Books | Source::Highlights | Source::Notes | Source::Words | Source::People | Source::Places => {
                self.say("looks through ");
                self.things(look, "your books", place);
            }
        }
    }

    fn things(&mut self, look: &Look, books: &str, place: &str) {
        let everything = look.shelf.as_ref().is_some_and(|id| self.open(id));
        match &look.from {
            Source::List(id) => self.list(id),
            Source::Books if everything => {}
            Source::Books => self.say(books),
            Source::Highlights => self.say("your highlights"),
            Source::Notes => self.say("your notes"),
            Source::Words => self.say("words you looked up"),
            Source::Chapters => self.say("chapters you have read"),
            Source::People => self.say("people you have met"),
            Source::Places => self.say("places you have been"),
            Source::Passages => self.say("what you have read"),
        }
        if let Some(id) = &look.shelf {
            if !everything {
                self.say(" on ");
            }
            self.choice(id);
        }
        let own = matches!(look.from, Source::List(_));
        let told = |test: &&Test| !(own && matches!(test.value, Point::YesNo(_)));
        for (index, test) in look.tests.iter().filter(told).enumerate() {
            if index > 0 {
                self.say(" and");
            }
            self.test(test, &format!("{place}.where.{index}"));
        }
        if let Some(most) = &look.most {
            self.say(", up to ");
            self.point(most, &format!("{place}.most"));
        }
    }

    fn others(&mut self, name: &str) {
        let mut looks = self.creation.rules.iter().flat_map(|rule| &rule.look);
        if let Some(look) = looks.find(|look| look.name == name) {
            self.things(look, "books", "");
        }
    }

    fn work(&mut self, work: &Work, place: &str) -> bool {
        match &work.does {
            Does::Matching {
                field, list, wanted, ..
            } => {
                let same = field.trim_end_matches("-key").replace('-', " ");
                self.say(&if *wanted {
                    format!("keeps those with the same {same} as ")
                } else {
                    "leaves out the ones in ".to_owned()
                });
                self.others(list);
            }
            Does::Pick { count, .. } => {
                self.say("picks ");
                self.point(count, &format!("{place}.pick.count"));
            }
            Does::First { count, .. } => {
                self.say("takes the first ");
                self.point(count, &format!("{place}.first.count"));
            }
            Does::Group { .. } => self.say("puts the same ones together"),
            Does::Ask(ask) => {
                self.say("asks your AI for this: ");
                self.turn(ask.want.clone(), format!("{place}.ask.want"));
            }
            Does::Keep { .. } | Does::Count(_) | Does::Compare { .. } | Does::Step { .. } => return false,
        }
        true
    }

    fn deed(&mut self, deed: &Deed) {
        match deed {
            Deed::Put { list, .. } => {
                self.say("adds to ");
                self.list(list);
            }
            Deed::Set { list, .. } => {
                self.say("updates ");
                self.list(list);
            }
            Deed::Message { .. } => self.say("sends you a message"),
            Deed::Join { .. } => self.say("joins the copies into one"),
            Deed::Send { to, .. } => {
                self.say("sends your words to ");
                self.choice(to);
            }
        }
    }

    fn clause(&mut self, clauses: &mut Vec<Sentence>, tell: impl FnOnce(&mut Self) -> bool) {
        let before = std::mem::take(&mut self.said);
        let told = tell(self);
        let clause = std::mem::replace(&mut self.said, before);
        if told {
            clauses.push(clause);
        }
    }

    fn join(&mut self, clauses: Vec<Sentence>) {
        let last = clauses.len().saturating_sub(1);
        for (index, clause) in clauses.into_iter().enumerate() {
            match index {
                0 => {}
                _ if index == last => self.say(" and "),
                _ => self.say(", "),
            }
            for said in clause {
                match said.change {
                    Some(change) => self.turn(said.words, change),
                    None => self.say(&said.words),
                }
            }
        }
    }

    fn rule(&mut self, rule: &Rule) {
        let at = format!("rules.{}", rule.id);
        for (index, when) in rule.when.iter().enumerate() {
            if index > 0 {
                self.say(", and ");
            }
            self.when(when, &format!("{at}.when.{index}"), index == 0);
        }
        self.say(", it ");
        let mut clauses = Vec::new();
        for look in rule.look.iter().filter(|look| !is_inner(rule, look)) {
            self.clause(&mut clauses, |words| {
                words.look(look, &format!("{at}.look.{}", look.name));
                true
            });
        }
        for work in &rule.work {
            self.clause(&mut clauses, |words| {
                words.work(work, &format!("{at}.work.{}", work.name))
            });
        }
        for then in &rule.then {
            self.clause(&mut clauses, |words| {
                words.deed(&then.does);
                true
            });
        }
        self.join(clauses);
        self.say(".");
    }

    fn show(&mut self, show: &Show, index: usize) {
        self.say(match show.at {
            Place::Home => "Home",
            Place::Page => "Its page",
            Place::BookPage => "A book's page",
            Place::ChapterEnd => "The end of a chapter",
            Place::TvPause => "The TV, when you pause,",
        });
        self.say(" shows ");
        let mut clauses = Vec::new();
        for look in &show.look {
            self.clause(&mut clauses, |words| {
                words.things(look, "books", &format!("shows.{index}.look.{}", look.name));
                true
            });
        }
        self.join(clauses);
        self.say(".");
    }
}

fn is_inner(rule: &Rule, look: &Look) -> bool {
    rule.work
        .iter()
        .any(|work| matches!(&work.does, Does::Matching { list, .. } if *list == look.name))
}

pub(crate) fn plain(creation: &Creation, chosen: &BTreeMap<String, String>) -> Plain {
    let told = |tell: &dyn Fn(&mut Words<'_>)| {
        let mut words = Words {
            creation,
            chosen,
            said: Vec::new(),
        };
        tell(&mut words);
        words.said
    };
    let asks = creation
        .rules
        .iter()
        .flat_map(|rule| &rule.work)
        .any(|work| matches!(work.does, Does::Ask(_)));
    Plain {
        rules: creation
            .rules
            .iter()
            .map(|rule| told(&|words| words.rule(rule)))
            .collect(),
        shows: creation
            .shows
            .iter()
            .enumerate()
            .map(|(index, show)| told(&|words| words.show(show, index)))
            .collect(),
        keeps: creation
            .lists
            .iter()
            .map(|list| told(&|words| words.list(&list.id)))
            .collect(),
        assistant: asks.then(|| told(&|words| words.say("It uses your AI account once each time."))),
    }
}
