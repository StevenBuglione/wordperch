use std::collections::BTreeMap;

use wordperch_contract::types as t;
use wordperch_core::java::Zone;
use wordperch_creations_api::format::{ChoiceKind, Place, When};
use wordperch_creations_api::library::{Library as _, Value};
use wordperch_creations_api::run::{
    Around, Asked, Because, Change, Kept, Language, Screen, Sentence, Shown, Stopped, Turns,
};
use wordperch_creations_api::{Creation, Creations as _};
use wordperch_helpers_api::{Chosen, Outcome};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::cover_checks::CoverState;
use wordperch_store::{Connection, Error, Result};

use super::super::catalog::Reader;
use super::library::{Own, minutes};
use super::pages::Nobody;
use super::unread::FAILED;
use crate::Services;

const LATELY: usize = 12;

pub(super) struct Here<'a, S> {
    pub(super) own: Own<'a, S>,
    pub(super) language: Language,
    pub(super) pace: i64,
    pub(super) today: i64,
}

#[derive(Clone, Copy)]
pub(super) struct Said<'a> {
    pub(super) creation: &'a Creation,
    pub(super) file: &'a str,
    pub(super) chosen: &'a Chosen,
}

#[derive(Debug, Default)]
struct Drawn {
    books: Vec<(String, Option<String>)>,
    quote: Option<(String, Option<String>)>,
    empty: Option<String>,
    press: Option<String>,
}

impl Drawn {
    fn take(&mut self, shown: Vec<Shown>) {
        for one in shown {
            match one {
                Shown::Book { book, note, .. } => self.books.push((book, note)),
                Shown::Covers { books, .. } => self.books.extend(books.into_iter().map(|book| (book, None))),
                Shown::Quote { text, book } => {
                    self.quote.get_or_insert((text, book));
                }
                Shown::Button(rule) => {
                    self.press.get_or_insert(rule);
                }
                Shown::Empty(words) => self.empty = Some(words),
                Shown::Section { parts, .. } => self.take(parts),
                Shown::Person { .. } | Shown::Row { .. } | Shown::Card { .. } | Shown::Path(_) | Shown::Form { .. } => {
                }
            }
        }
    }
}

fn press(creation: &Creation, rule: &str) -> Option<t::HelperPress> {
    let words = creation.rule(rule)?.when.iter().find_map(|when| match when {
        When::Press { label, .. } => Some(label.clone()),
        When::Time { .. } | When::Event { .. } => None,
    })?;
    Some(t::HelperPress {
        rule: rule.to_owned(),
        words,
    })
}

fn waited(creation: &Creation) -> impl Iterator<Item = (&str, &str)> {
    creation.rules.iter().flat_map(|rule| {
        rule.when.iter().filter_map(|when| match when {
            When::Event { kind, .. } => Some((rule.id.as_str(), kind.as_str())),
            When::Time { .. } | When::Press { .. } => None,
        })
    })
}

pub(super) fn lost<S: Services>(own: &Own<'_, S>, said: Said<'_>) -> Vec<String> {
    let choices = said.creation.choices.iter().filter(|choice| {
        said.chosen
            .get(&choice.id)
            .map_or(!choice.optional, |chosen| !own.still_there(choice.kind, chosen))
    });
    choices.map(|choice| choice.id.clone()).collect()
}

impl<'a, S: Services> Here<'a, S> {
    pub(super) const fn new(
        db: &'a Connection,
        (reader, view): (&'a Reader, &'a View),
        zone: &'a Zone,
        (language, pace): (Language, i64),
        today: i64,
    ) -> Self {
        Self {
            own: Own::new(db, reader, view, zone, pace),
            language,
            pace,
            today,
        }
    }

    pub(super) fn around(&self, around: Around<'_>) -> String {
        S::Creations::around(around, self.language)
    }

    pub(super) const fn asked<'b>(
        &self,
        said: Said<'b>,
        kept: &'b Kept,
        because: Because,
        screen: Screen,
    ) -> Asked<'b> {
        Asked {
            today: self.today,
            language: self.language,
            chosen: said.chosen,
            kept,
            because,
            open_book: None,
            screen,
        }
    }

    pub(super) fn books(&self, wanted: Vec<(String, Option<String>)>) -> Result<Vec<t::HelperBook>> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<String> = wanted.iter().map(|(id, _)| id.clone()).collect();
        let known = self.own.named(&ids)?;
        let covers = self.own.covers(&ids)?;
        let mut books = Vec::with_capacity(wanted.len());
        for (id, day) in wanted {
            let Some(book) = known.get(&id) else {
                continue;
            };
            let place = self.own.reading(&id)?;
            let length = (place.is_none() && book.words > 0)
                .then(|| self.around(Around::Length(minutes(book.words, self.pace))));
            let place = place.unwrap_or_default();
            books.push(t::HelperBook {
                title: book.title.clone(),
                author: book.author.clone(),
                length,
                day,
                progress_percent: place.percent,
                words_left: place.words_left,
                minutes_left: place.minutes_left,
                cover_state: covers.get(&id).map(|state| match state {
                    CoverState::None => t::CoverState::None,
                    CoverState::Replaced => t::CoverState::Replaced,
                    CoverState::Original => t::CoverState::Original,
                }),
                id,
            });
        }
        Ok(books)
    }

    pub(super) fn pictured(&self, ids: Vec<String>) -> Result<Vec<t::HelperBook>> {
        self.books(ids.into_iter().map(|id| (id, None)).collect())
    }

    pub(super) fn card(&self, said: Said<'_>, kept: &Kept, screen: Screen) -> Result<t::HelperCard> {
        let asked = self.asked(said, kept, Because::Looking, screen);
        let shown = match S::Creations::show(said.creation, Place::Home, &asked, &self.own) {
            Ok(shown) => shown,
            Err(Stopped::ChooseAgain(_)) => Vec::new(),
            Err(_) => return Err(self.own.sound().err().unwrap_or(Error::Failure(FAILED))),
        };
        self.own.sound()?;
        let mut drawn = Drawn::default();
        drawn.take(shown);
        let quote = match drawn.quote {
            None => None,
            Some((text, None)) => Some(t::HelperQuote { text, book: None }),
            Some((text, Some(book))) => {
                let book = self.books(vec![(book, None)])?.pop();
                book.map(|book| t::HelperQuote { text, book: Some(book) })
            }
        };
        Ok(t::HelperCard {
            books: self.books(drawn.books)?,
            quote,
            empty: drawn.empty,
            press: drawn.press.and_then(|rule| press(said.creation, &rule)),
            diary: None,
        })
    }

    pub(super) fn chosen_words(&self, said: Said<'_>, lost: &[String]) -> Result<BTreeMap<String, String>> {
        let mut words = S::Creations::chosen_words(said.creation, said.chosen, lost, self.language);
        for choice in &said.creation.choices {
            let known = match (choice.kind, said.chosen.get(&choice.id)) {
                (ChoiceKind::Shelf | ChoiceKind::Collection | ChoiceKind::OwnCollection, Some(Value::Text(id))) => {
                    let mut all = self.own.shelves()?.iter();
                    all.find(|one| one.id == *id).map(|one| one.name.clone())
                }
                (ChoiceKind::Book, Some(Value::Book(id))) => {
                    let found = self.own.named(std::slice::from_ref(id))?;
                    found.into_values().next().map(|book| book.title)
                }
                _ => None,
            };
            if let Some(known) = known
                && !lost.contains(&choice.id)
            {
                words.insert(choice.id.clone(), known);
            }
        }
        Ok(words)
    }

    pub(super) fn outcome(&self, said: Said<'_>, rule: &str, kept: &Kept, because: Because) -> Result<Outcome> {
        let asked = self.asked(said, kept, because, Screen::Own);
        let ran = S::Creations::run(said.creation, rule, &asked, &self.own, None::<&Nobody>);
        self.own.sound()?;
        Ok(match ran {
            Ok(ran) => Outcome::Ran(ran.changes),
            Err(Stopped::ChooseAgain(id)) => {
                Outcome::Waiting(self.question(said, std::slice::from_ref(&id))?.unwrap_or_default())
            }
            Err(_) => Outcome::Failed,
        })
    }

    fn turn(&self, said: Said<'_>, place: &str, lost: &[String]) -> Result<Option<t::HelperTurn>> {
        let Some(turn) = S::Creations::turn(said.file, said.chosen, place, self.language) else {
            return Ok(None);
        };
        let plain = |value: String, words: String| t::HelperOption {
            value,
            words,
            count: None,
            books: None,
        };
        let (kind, options) = match turn.turns {
            Turns::One(all) => {
                let options = all.into_iter().map(|one| plain(one.value, one.words)).collect();
                (t::HelperTurnKind::One, options)
            }
            Turns::Clock => (t::HelperTurnKind::Clock, Vec::new()),
            Turns::Own(chosen @ (ChoiceKind::Shelf | ChoiceKind::Collection | ChoiceKind::OwnCollection)) => {
                let mut options = Vec::new();
                for one in self.own.collections(chosen)? {
                    options.push(t::HelperOption {
                        count: i64::try_from(one.count).ok(),
                        books: Some(self.pictured(one.books)?),
                        ..plain(one.id, one.name)
                    });
                }
                (t::HelperTurnKind::Collection, options)
            }
            Turns::Own(_) => return Ok(None),
        };
        let gone = place
            .strip_prefix("choices.")
            .is_some_and(|id| lost.iter().any(|lost| lost == id));
        Ok(Some(t::HelperTurn {
            place: place.to_owned(),
            title: turn.title,
            now: turn.now,
            kind,
            optional: turn.optional.then_some(true),
            lost: gone.then_some(true),
            options,
        }))
    }

    fn sentence(&self, said: Said<'_>, sentence: Sentence, lost: &[String]) -> Result<t::HelperSentence> {
        let words = sentence.into_iter().map(|word| {
            let turn = match &word.change {
                Some(place) => self.turn(said, place, lost)?,
                None => None,
            };
            Ok(t::HelperWord { text: word.words, turn })
        });
        Ok(t::HelperSentence {
            words: words.collect::<Result<_>>()?,
        })
    }

    pub(super) fn sentences(
        &self,
        said: Said<'_>,
        lost: &[String],
    ) -> Result<(Vec<t::HelperSentence>, Vec<t::HelperSentence>)> {
        let words = self.chosen_words(said, lost)?;
        let plain = S::Creations::plain(said.creation, &words, self.language);
        let told = |all: Vec<Sentence>| {
            let all = all.into_iter().map(|one| self.sentence(said, one, lost));
            all.collect::<Result<Vec<_>>>()
        };
        if plain.rules.is_empty() {
            return Ok((told(plain.shows)?, Vec::new()));
        }
        Ok((told(plain.rules)?, told(plain.shows)?))
    }

    pub(super) fn in_words(&self, said: Said<'_>) -> Result<String> {
        let words = self.chosen_words(said, &[])?;
        let plain = S::Creations::plain(said.creation, &words, self.language);
        let all = if plain.rules.is_empty() {
            plain.shows
        } else {
            plain.rules
        };
        let whole = |sentence: Sentence| sentence.into_iter().map(|word| word.words).collect::<String>();
        Ok(all.into_iter().map(whole).collect::<Vec<_>>().join(" "))
    }

    pub(super) fn question(&self, said: Said<'_>, lost: &[String]) -> Result<Option<String>> {
        let Some(first) = lost.first() else {
            return Ok(None);
        };
        Ok(self.chosen_words(said, lost)?.remove(first))
    }

    pub(super) fn moment(&self, zone: &Zone, at: i64) -> String {
        let local = at + i64::from(zone.offset_at(at));
        let minute = u16::try_from(local.rem_euclid(86_400) / 60).unwrap_or(0);
        self.around(Around::Moment {
            day: zone.day_of(at),
            today: self.today,
            minute,
        })
    }

    pub(super) fn may(&self, creation: &Creation) -> String {
        self.around(Around::May(creation))
    }

    pub(super) fn before(&self, creation: &Creation) -> String {
        self.around(Around::Before(creation))
    }

    pub(super) fn first(&self, creation: &Creation) -> String {
        self.around(Around::First(creation))
    }

    pub(super) fn waits(&self, creation: &Creation) -> Option<String> {
        Some(self.around(Around::Waits(creation))).filter(|words| !words.is_empty())
    }

    pub(super) fn found(&self) -> String {
        self.around(Around::Found)
    }

    pub(super) fn lately(&self, said: Said<'_>, kept: &mut Kept) -> Result<bool> {
        let mut events = Vec::new();
        for (rule, kind) in waited(said.creation) {
            let rows = self.own.lately(kind, LATELY)?;
            events.extend(rows.into_iter().map(|row| (rule, row)));
        }
        for (rule, event) in events {
            let asked = self.asked(said, kept, Because::Event(event), Screen::Own);
            let ran = S::Creations::run(said.creation, rule, &asked, &self.own, None::<&Nobody>);
            self.own.sound()?;
            let Ok(ran) = ran else {
                return Ok(false);
            };
            if ran.changes.iter().any(|change| matches!(change, Change::Put { .. })) {
                drop(S::Creations::keep(said.creation, kept, &ran.changes));
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn one_of(&self, fits: usize) -> Option<String> {
        (fits > 1).then(|| self.around(Around::OneOf(fits)))
    }

    pub(super) fn unwritten(&self) -> String {
        self.around(Around::Unwritten)
    }

    pub(super) fn stopped(&self) -> String {
        self.around(Around::Stopped)
    }
}
