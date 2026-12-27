mod around;
mod calendar;
mod english;
mod phrase;
mod spanish;
mod things;
mod traces;
mod turning;

pub(crate) use around::around;
pub(crate) use turning::{chosen_words, turn_of, turned};

use std::collections::BTreeMap;

use wordperch_creations_api::format::{
    Creation, Deed, Does, Draws, Part, Piece, Place, Point, Rule, Show, Source, Then, When, Work,
};
use wordperch_creations_api::run::{Language, Plain, Sentence};

use phrase::{Phrase, Tongue, add, capital, fill, has_comma, said, turn};
use traces::{
    comes_back, in_order, is_answer, never_twice, only_from, only_remembers, placed, remembers, start_of,
    told_and_shown, told_later, typed_for,
};

struct Teller<'a> {
    creation: &'a Creation,
    chosen: &'a BTreeMap<String, String>,
    tongue: &'a dyn Tongue,
}

fn happening(kind: &str) -> Phrase {
    match kind {
        "book.finished" => Phrase::BookFinished,
        "chapter.completed" => Phrase::ChapterFinished,
        "highlight.created" => Phrase::Highlighted,
        "note.created" => Phrase::NoteWritten,
        "quiz.completed" => Phrase::QuizFinished,
        "book.added" => Phrase::BookAdded,
        _ => Phrase::WordLookedUp,
    }
}

fn grouped<'a>(show: &'a Show, look: &str) -> Option<&'a Vec<String>> {
    show.work.iter().find_map(|work| match &work.does {
        Does::Group { of, by, .. } if of == look => Some(by),
        Does::Group { .. }
        | Does::Keep { .. }
        | Does::Matching { .. }
        | Does::First { .. }
        | Does::Pick { .. }
        | Does::Count(_)
        | Does::Compare { .. }
        | Does::Step { .. }
        | Does::Ask(_) => None,
    })
}

fn form(parts: &[Part]) -> Option<&str> {
    parts.iter().find_map(|part| {
        let Draws::Form(id) = &part.draws else {
            return None;
        };
        Some(id.as_str())
    })
}

impl Teller<'_> {
    fn fill(&self, phrase: Phrase, slots: &[&Sentence]) -> Sentence {
        fill(self.tongue.phrase(phrase), slots)
    }

    fn named(&self, words: &str) -> Sentence {
        self.fill(Phrase::Named, &[&said(words)])
    }

    fn list(&self, id: &str) -> Sentence {
        self.named(self.creation.list(id).map_or_default(|list| list.label.as_str()))
    }

    fn joined(&self, clauses: Vec<Sentence>) -> Sentence {
        let count = clauses.len();
        let inset = count > 2 || clauses.iter().any(has_comma);
        let mut all = Vec::new();
        for (index, clause) in clauses.into_iter().enumerate() {
            match index {
                0 => {}
                _ if index + 1 < count => add(&mut all, said(", ")),
                _ if inset => add(&mut all, said(self.tongue.phrase(Phrase::CommaAnd))),
                _ => add(&mut all, said(self.tongue.phrase(Phrase::And))),
            }
            add(&mut all, clause);
        }
        all
    }

    fn at(&self, day: Option<&Point>, at: &str, place: &str) -> Sentence {
        let (hour, minute) = at.split_once(':').unwrap_or((at, "0"));
        let clock = self
            .tongue
            .clock(hour.parse().unwrap_or(0), minute.parse().unwrap_or(0));
        let clock = turn(clock, format!("{place}.time.at"));
        let day = match day {
            Some(Point::Choice(id)) => self.choice(id, None),
            Some(Point::Words(pieces)) => {
                let day = pieces.first().map_or("", |piece| match piece {
                    Piece::Said(day) => day.as_str(),
                    Piece::Slot(_) => "",
                });
                turn(self.tongue.weekday(day), format!("{place}.time.day"))
            }
            Some(_) | None => {
                let day = turn(self.tongue.every_day(), format!("{place}.time.day"));
                return self.fill(Phrase::Every, &[&day, &clock]);
            }
        };
        self.fill(Phrase::Every, &[&day, &clock])
    }

    fn when(&self, rule: &Rule, when: &When, place: &str) -> Sentence {
        let (kind, book) = match when {
            When::Time { day, at, .. } => return self.at(day.as_ref(), at, place),
            When::Press { label, .. } => return self.fill(Phrase::Tapped, &[&self.named(label)]),
            When::Event { kind, book } => (kind, book),
        };
        let mut all = match book {
            Some(id) if happening(kind) == Phrase::ChapterFinished => {
                self.fill(Phrase::ChapterFinishedOf, &[&self.choice(id, None)])
            }
            Some(_) | None => said(self.tongue.phrase(happening(kind))),
        };
        if let Some(shelf) = only_from(rule) {
            add(&mut all, self.fill(Phrase::FromShelf, &[&self.choice(shelf, None)]));
        }
        for work in &rule.work {
            if let Some(like) = self.like(rule, work) {
                add(&mut all, like);
            }
        }
        all
    }

    fn like(&self, rule: &Rule, work: &Work) -> Option<Sentence> {
        let Does::Matching {
            of,
            field,
            list,
            wanted: true,
            ..
        } = &work.does
        else {
            return None;
        };
        let look = rule.look.iter().find(|look| look.name == *of)?;
        if !traces::is_event(look) {
            return None;
        }
        let other = rule.look.iter().find(|look| look.name == *list)?;
        let mut one = said(self.tongue.phrase(Phrase::OneOfBooks));
        let at = format!("rules.{}.look.{list}", rule.id);
        add(&mut one, self.which(&placed(&other.tests, &at)));
        Some(if field == "author-key" {
            self.fill(Phrase::BySameAuthorAs, &[&one])
        } else {
            self.fill(Phrase::WithSameAs, &[&said(self.tongue.field(field)), &one])
        })
    }

    fn picks(&self, rule: &Rule, of: &str, at: &str, count: &Sentence, next: bool) -> Sentence {
        let Some((look, tests)) = start_of(rule, of, at) else {
            return Vec::new();
        };
        let mut all = if next && only_from(rule).is_some() {
            let mut all = count.clone();
            add(&mut all, self.which(&tests));
            all
        } else {
            self.things(look, &tests, Some(count), &format!("{at}.look.{}", look.name))
        };
        if never_twice(rule) {
            add(&mut all, said(self.tongue.phrase(Phrase::Never)));
        }
        self.fill(Phrase::Picks, &[&all])
    }

    fn asks(&self, rule: &Rule, about: &str, want: &str, place: String) -> Sentence {
        let want = turn(want.trim_end_matches('.'), place);
        let phrase = match start_of(rule, about, "") {
            Some((look, _)) if look.from != Source::Passages => Phrase::AsksAbout,
            Some((look, _)) if look.chapter.is_none() => Phrase::AsksAboutSoFar,
            Some(_) => Phrase::AsksAboutIt,
            None => Phrase::AsksAbout,
        };
        self.fill(phrase, &[&want])
    }

    fn work(&self, rule: &Rule, work: &Work, at: &str) -> Option<Sentence> {
        let place = format!("{at}.work.{}", work.name);
        let source = |of: &str| start_of(rule, of, at).map_or(Source::Books, |(look, _)| look.from.clone());
        Some(match &work.does {
            Does::Matching {
                list, wanted: false, ..
            } if remembers(rule, list) => return None,
            Does::Matching {
                list, wanted: false, ..
            } => {
                let list = rule.look.iter().find(|look| look.name == *list)?;
                let place = format!("{at}.look.{}", list.name);
                let others = self.things(list, &placed(&list.tests, &place), None, &place);
                self.fill(Phrase::LeavesOut, &[&others])
            }
            Does::Matching { .. } if self.like(rule, work).is_some() => return None,
            Does::Matching { field, list, .. } => {
                let list = rule.look.iter().find(|look| look.name == *list)?;
                let place = format!("{at}.look.{}", list.name);
                let others = self.things(list, &placed(&list.tests, &place), None, &place);
                self.fill(Phrase::KeepsThoseIn, &[&said(self.tongue.field(field)), &others])
            }
            Does::Pick { of, count } => {
                let count = self.count(count, &format!("{place}.pick.count"), &source(of));
                self.picks(rule, of, at, &count, false)
            }
            Does::First { of, count } => {
                let place = format!("{place}.first.count");
                let count = if let Point::Number(number) = count {
                    turn(self.tongue.next(*number), place)
                } else {
                    self.count(count, &place, &source(of))
                };
                self.picks(rule, of, at, &count, true)
            }
            Does::Group { .. } => said(self.tongue.phrase(Phrase::PutsTogether)),
            Does::Ask(ask) => self.asks(rule, &ask.about, &ask.want, format!("{place}.ask.want")),
            Does::Keep { .. } | Does::Count(_) | Does::Compare { .. } | Does::Step { .. } => return None,
        })
    }

    fn look(&self, rule: &Rule, index: usize, at: &str) -> Option<Sentence> {
        let look = rule.look.get(index).filter(|look| !told_later(rule, look))?;
        if traces::is_event(look) {
            return Some(said(self.tongue.phrase(Phrase::LooksAtIt)));
        }
        if look.from == Source::Passages {
            let whole = look.chapter.is_none();
            let phrase = if whole { Phrase::ReadsSoFar } else { Phrase::ReadsIt };
            return Some(said(self.tongue.phrase(phrase)));
        }
        let place = format!("{at}.look.{}", look.name);
        let things = self.things(look, &placed(&look.tests, &place), None, &place);
        let own = matches!(look.from, Source::List(_)) && look.most.is_some();
        let phrase = if own { Phrase::Picks } else { Phrase::LooksThrough };
        Some(self.fill(phrase, &[&things]))
    }

    fn sets(&self, rule: &Rule, list: &str, row: &[(String, Point)], place: String) -> Option<Sentence> {
        let alone = rule
            .then
            .iter()
            .all(|then| matches!(then.does, Deed::Set { .. } | Deed::Put { .. }));
        match comes_back(self.creation, list, row) {
            Some(Point::Number(days)) => {
                let days = turn(self.tongue.days(days.unsigned_abs(), false), place);
                Some(self.fill(Phrase::ComesBackIn, &[&days]))
            }
            Some(_) => Some(said(self.tongue.phrase(Phrase::ComesBackLater))),
            None => alone.then(|| self.fill(Phrase::Updates, &[&self.list(list)])),
        }
    }

    fn deed(&self, rule: &Rule, then: &Then, at: &str) -> Option<Sentence> {
        Some(match &then.does {
            Deed::Put { .. } if only_remembers(rule, then) || told_and_shown(self.creation, rule, then) => return None,
            Deed::Put { list, .. } => match typed_for(self.creation, list) {
                Some(label) => self.fill(Phrase::AsksYou, &[&self.named(label)]),
                None if is_answer(rule, then) => self.fill(Phrase::AddsAnswers, &[&self.list(list)]),
                None if then.each.is_some() => self.fill(Phrase::AddsThem, &[&self.list(list)]),
                None => self.fill(Phrase::AddsIt, &[&self.list(list)]),
            },
            Deed::Set { list, row } => return self.sets(rule, list, row, format!("{at}.then.days")),
            Deed::Message { .. } => said(self.tongue.phrase(Phrase::Messages)),
            Deed::Join { books, .. } => {
                let (look, tests) = start_of(rule, books, at)?;
                self.fill(Phrase::Joins, &[&self.things(look, &tests, None, at)])
            }
            Deed::Shelve { shelf, .. } => {
                let phrase = if then.each.is_some() {
                    Phrase::AddsThem
                } else {
                    Phrase::AddsIt
                };
                self.fill(phrase, &[&self.choice(shelf, None)])
            }
            Deed::Write { lines, .. } => self.fill(Phrase::Writes, &[&self.choice(lines, None)]),
            Deed::Send { to, .. } => self.fill(Phrase::Sends, &[&self.choice(to, None)]),
        })
    }

    fn rule(&self, rule: &Rule) -> Sentence {
        let at = format!("rules.{}", rule.id);
        let taps = |when: &When| matches!(when, When::Press { .. });
        let only_taps = rule.when.iter().all(taps);
        let whens = rule
            .when
            .iter()
            .enumerate()
            .filter(|(_, when)| only_taps || !taps(when))
            .map(|(index, when)| self.when(rule, when, &format!("{at}.when.{index}")));
        let whens = self.joined(whens.collect());
        let looks = (0..rule.look.len()).filter_map(|index| self.look(rule, index, &at));
        let works = in_order(rule).filter_map(|work| self.work(rule, work, &at));
        let deeds = rule.then.iter().filter_map(|then| self.deed(rule, then, &at));
        let does = self.joined(looks.chain(works).chain(deeds).collect());
        let timed = matches!(rule.when.first(), Some(When::Time { .. }));
        let phrase = if timed { Phrase::Timed } else { Phrase::Happened };
        capital(self.fill(phrase, &[&whens, &does]))
    }

    fn shown(&self, show: &Show, at: &str) -> Sentence {
        let looks = show.look.iter().map(|look| {
            let place = format!("{at}.look.{}", look.name);
            let things = self.things(look, &placed(&look.tests, &place), None, &place);
            grouped(show, &look.name).map_or(things.clone(), |by| {
                let mut all = things;
                let by: Vec<&str> = by.iter().map(String::as_str).collect();
                add(&mut all, self.same(&by));
                self.fill(Phrase::SideBySide, &[&all])
            })
        });
        self.joined(looks.collect())
    }

    fn label(&self, rule: &str) -> Sentence {
        let whens = self.creation.rule(rule).map_or_default(|rule| rule.when.as_slice());
        let label = whens.iter().find_map(|when| match when {
            When::Press { label, .. } => Some(label.as_str()),
            When::Time { .. } | When::Event { .. } => None,
        });
        self.named(label.unwrap_or_default())
    }

    fn shows(&self) -> Vec<Sentence> {
        let mut all: Vec<(Vec<Place>, Phrase, Sentence)> = Vec::new();
        for (index, show) in self.creation.shows.iter().enumerate() {
            let (phrase, what) = match form(&show.parts) {
                Some(rule) => (Phrase::YouCanTap, self.label(rule)),
                None => (Phrase::YouSee, self.shown(show, &format!("shows.{index}"))),
            };
            let fixed = what.iter().all(|piece| piece.change.is_none());
            match all
                .iter_mut()
                .find(|(_, own, seen)| fixed && *own == phrase && *seen == what)
            {
                Some((places, ..)) => places.push(show.at),
                None => all.push((vec![show.at], phrase, what)),
            }
        }
        let told = all.into_iter().map(|(places, phrase, what)| {
            let places = places.into_iter().map(|place| said(self.tongue.place(place)));
            capital(self.fill(phrase, &[&self.joined(places.collect()), &what]))
        });
        told.collect()
    }
}

pub(crate) fn tongue(language: Language) -> &'static dyn Tongue {
    match language {
        Language::English => &english::English,
        Language::Spanish => &spanish::Spanish,
    }
}

pub(crate) fn plain(creation: &Creation, chosen: &BTreeMap<String, String>, language: Language) -> Plain {
    let teller = Teller {
        creation,
        chosen,
        tongue: tongue(language),
    };
    let works = creation.rules.iter().flat_map(|rule| &rule.work);
    let asks = works.filter_map(|work| {
        let Does::Ask(ask) = &work.does else {
            return None;
        };
        Some(if ask.claims() {
            Phrase::AsksTwice
        } else {
            Phrase::AsksOnce
        })
    });
    let asks = asks.max_by_key(|phrase| *phrase == Phrase::AsksTwice);
    Plain {
        rules: creation.rules.iter().map(|rule| teller.rule(rule)).collect(),
        shows: teller.shows(),
        keeps: creation.lists.iter().map(|list| teller.list(&list.id)).collect(),
        assistant: asks.map(|phrase| said(teller.tongue.phrase(phrase))),
    }
}
