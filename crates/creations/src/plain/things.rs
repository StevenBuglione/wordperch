use wordperch_creations_api::format::{ChoiceKind, How, Look, Piece, Point, Source, Start, Test};
use wordperch_creations_api::run::Sentence;

use super::Teller;
use super::phrase::{Much, Phrase, add, fill, said, turn};
use super::traces::{Placed, picked_by_time};

fn literal(point: &Point) -> Option<&str> {
    let Point::Words(pieces) = point else {
        return None;
    };
    pieces.first().and_then(|piece| match piece {
        Piece::Said(said) => Some(said.as_str()),
        Piece::Slot(_) => None,
    })
}

const fn is_same(test: &Test) -> bool {
    matches!(test.value, Point::Row(_) | Point::Event(_) | Point::Typed(_)) && matches!(test.how, How::Is)
}

impl Teller<'_> {
    pub(super) fn open(&self, id: &str) -> bool {
        self.creation.choice(id).is_some_and(|choice| choice.optional) && !self.chosen.contains_key(id)
    }

    pub(super) fn choice(&self, id: &str, source: Option<&Source>) -> Sentence {
        let Some(choice) = self.creation.choice(id) else {
            return Vec::new();
        };
        let words = self
            .chosen
            .get(id)
            .cloned()
            .unwrap_or_else(|| match (&choice.start, choice.kind) {
                (Some(Start::Number(number)), ChoiceKind::Minutes) => self.tongue.minutes(*number),
                (Some(Start::Number(number)), ChoiceKind::Lines) => self.tongue.lines(*number).to_owned(),
                (Some(Start::Number(number)), _) => self.tongue.few(*number, source),
                (Some(Start::Word(word)), _) => self.tongue.weekday(word),
                (None, _) if choice.optional => self.tongue.phrase(Phrase::YourBooks).to_owned(),
                (None, _) => self.tongue.phrase(Phrase::Which).replace("{}", &choice.label),
            });
        turn(words, format!("choices.{id}"))
    }

    pub(super) fn count(&self, point: &Point, place: &str, source: &Source) -> Sentence {
        if let Point::Choice(id) = point {
            self.choice(id, Some(source))
        } else if let Point::Number(number) = point {
            turn(self.tongue.few(*number, Some(source)), place)
        } else {
            said("…")
        }
    }

    fn value(&self, test: &Test, place: &str) -> Sentence {
        match (&test.value, test.field.as_str()) {
            (Point::Choice(id), _) => self.choice(id, None),
            (Point::Number(number), "minutes") => turn(self.tongue.minutes(*number), place),
            (Point::Number(number), _) => turn(number.to_string(), place),
            (Point::Words(_), _) => turn(literal(&test.value).unwrap_or("…"), place),
            (Point::Today, _) => said(self.tongue.phrase(Phrase::Today)),
            _ => said("…"),
        }
    }

    fn dated(&self, test: &Test, place: &str) -> Option<Sentence> {
        let Point::DaysFromToday(days) = &test.value else {
            return None;
        };
        let Point::Number(days) = days.as_ref() else {
            return None;
        };
        let last = test.how == How::AtLeast;
        let phrase = match (test.field.as_str(), last) {
            ("finished", true) => Phrase::FinishedLast,
            ("finished", false) => Phrase::FinishedBefore,
            (_, true) => Phrase::AddedLast,
            (_, false) => Phrase::AddedBefore,
        };
        let days = turn(self.tongue.days(days.unsigned_abs(), last), place);
        Some(self.fill(phrase, &[&days]))
    }

    fn told(&self, test: &Test, place: &str) -> Sentence {
        let whole = match (test.field.as_str(), test.how, literal(&test.value)) {
            ("state", How::Is, Some("not-started")) => Some(Phrase::NotStarted),
            ("state", How::Is, Some("reading")) => Some(Phrase::Reading),
            ("state", How::Is, Some("finished")) => Some(Phrase::Finished),
            ("state", How::IsNot, Some("finished")) => Some(Phrase::NotFinished),
            ("due", How::AtMost, _) => Some(Phrase::Due),
            _ => None,
        };
        if let Some(whole) = whole {
            return said(self.tongue.phrase(whole));
        }
        if let Some(dated) = self.dated(test, place) {
            return dated;
        }
        let value = self.value(test, place);
        let field = said(self.tongue.field(&test.field));
        match (test.field.as_str(), test.how) {
            ("minutes", How::AtMost) => self.fill(Phrase::Long, &[&value]),
            ("percent", How::AtLeast) => self.fill(Phrase::PercentRead, &[&value]),
            (_, How::Is) => self.fill(Phrase::Is, &[&field, &value]),
            (_, How::IsNot) => self.fill(Phrase::IsNot, &[&field, &value]),
            (_, How::AtLeast) => self.fill(Phrase::AtLeast, &[&value, &field]),
            (_, How::AtMost) => self.fill(Phrase::AtMost, &[&value, &field]),
        }
    }

    pub(super) fn same(&self, fields: &[&str]) -> Sentence {
        let fields: Vec<Sentence> = fields.iter().map(|field| said(self.tongue.field(field))).collect();
        self.fill(Phrase::WithSame, &[&self.joined(fields)])
    }

    pub(super) fn which(&self, tests: &[Placed<'_>]) -> Sentence {
        let finished = tests.iter().any(|(test, _)| test.field == "finished");
        let same: Vec<&str> = tests
            .iter()
            .filter(|(test, _)| is_same(test))
            .map(|(test, _)| test.field.as_str())
            .collect();
        let mut which: Vec<Sentence> = Vec::new();
        if !same.is_empty() {
            which.push(self.same(&same));
        }
        for (test, place) in tests {
            let known = is_same(test) || matches!(test.value, Point::YesNo(_)) || finished && test.field == "state";
            if !known {
                which.push(self.told(test, place));
            }
        }
        let mut all = Vec::new();
        for (index, one) in which.into_iter().enumerate() {
            if index > 0 {
                add(&mut all, said(","));
            }
            add(&mut all, one);
        }
        all
    }

    fn noun(&self, look: &Look, much: Much, count: Option<&Sentence>) -> Sentence {
        let filled = |much: Much, count: &Sentence| fill(self.tongue.things(&look.from, much), &[count]);
        let Some(id) = &look.shelf else {
            return match count {
                Some(count) => filled(much, count),
                None => said(self.tongue.things(&look.from, much)),
            };
        };
        let named = self.choice(id, None);
        let of = if self.open(id) {
            named.clone()
        } else {
            self.fill(Phrase::BooksOn, &[&named])
        };
        let Some(count) = count else {
            return of;
        };
        if much == Much::UpTo {
            let mut all = filled(Much::UpTo, count);
            add(&mut all, self.fill(Phrase::FromShelf, &[&named]));
            return all;
        }
        let own = self.tongue.things(&Source::Books, Much::Your);
        fill(
            &self.tongue.things(&Source::Books, Much::Of).replace(own, "{}"),
            &[count, &of],
        )
    }

    pub(super) fn things(&self, look: &Look, tests: &[Placed<'_>], picked: Option<&Sentence>, at: &str) -> Sentence {
        if let Source::List(list) = &look.from {
            return self.own(look, list, tests, at);
        }
        if matches!(look.book, Some(Point::OpenBook)) {
            let things = said(self.tongue.things(&look.from, Much::All));
            return self.fill(Phrase::InThisBook, &[&things]);
        }
        let most = look
            .most
            .as_ref()
            .map(|most| self.count(most, &format!("{at}.most"), &look.from));
        let mut all = match (picked, &most) {
            (Some(count), _) => self.noun(look, Much::Of, Some(count)),
            (None, Some(most)) => self.noun(look, Much::UpTo, Some(most)),
            (None, None) if tests.is_empty() => self.noun(look, Much::Your, None),
            (None, None) => self.noun(look, Much::All, None),
        };
        add(&mut all, self.which(tests));
        all
    }

    fn own(&self, look: &Look, list: &str, tests: &[Placed<'_>], at: &str) -> Sentence {
        let name = self.list(list);
        let newest = look.sort.as_ref().is_some_and(|sort| sort.down);
        if newest && look.most == Some(Point::Number(1)) {
            return said(self.tongue.phrase(Phrase::Latest));
        }
        if let Some(most) = &look.most {
            let most = self.count(most, &format!("{at}.most"), &look.from);
            if newest {
                return self.fill(Phrase::LatestFew, &[&most]);
            }
            return self.fill(Phrase::UpToFrom, &[&most, &self.which(tests), &name]);
        }
        let picked = tests
            .iter()
            .any(|(test, _)| test.value == Point::YesNo(true) && picked_by_time(self.creation, list, &test.field));
        if picked {
            said(self.tongue.phrase(Phrase::Picked))
        } else {
            name
        }
    }
}
