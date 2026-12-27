use std::sync::Arc;

use serde_json::{Map, Value as Json, json};
use wordperch_contract::types as t;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::library::Value;
use wordperch_creations_api::run::Sentence;
use wordperch_helpers_api::{Door, Helper, Helpers as _};
use wordperch_permissions_api::{Permission, Through};
use wordperch_store::{Connection, Error, Result, now};

use super::pages::{INVALID, Made, fingerprint, zone};
use super::told::{Here, Said, lost};
use super::unread::FAILED;
use super::{Opened, timer};
use crate::Services;
use crate::api::Api;
use crate::api::access::private_to_ai;
use crate::api::account::Stop;

pub(in crate::api) const WORDS_AT_ONCE: usize = 6;
pub(in crate::api) type Told = Map<String, Json>;

const VALUES: usize = 40;
const LATELY: usize = 5;
const PRIVATE: &str = "helper_private";

pub(in crate::api) struct Asking(Opened);

pub(in crate::api) struct Heard {
    pub(in crate::api) id: String,
    pub(in crate::api) name: String,
    pub(in crate::api) told: Told,
}

pub(in crate::api) struct Suggested {
    pub(in crate::api) name: String,
    pub(in crate::api) now: String,
    pub(in crate::api) then: String,
    pub(in crate::api) card: Json,
}

pub(in crate::api) async fn by_an_agent<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
) -> std::result::Result<Asking, Stop> {
    let agent = (Through::Agent, Permission::UseAi);
    timer::reach(api, principal, agent).await.map(Asking)
}

pub(in crate::api) fn may_be_asked<S: Services>(db: &Connection, principal: &str) -> Result<bool> {
    Ok(S::Helpers::door(db, principal)? == Door::Helpers)
}

const fn state_word(state: t::HelperState) -> &'static str {
    match state {
        t::HelperState::On => "on",
        t::HelperState::Paused => "paused",
        t::HelperState::Waiting => "waiting for the reader to choose something again",
        t::HelperState::Stopped => "stopped after failing",
    }
}

const fn ended_word(ended: t::HelperRunEnded) -> &'static str {
    match ended {
        t::HelperRunEnded::Done => "done",
        t::HelperRunEnded::Nothing => "nothing fitted",
        t::HelperRunEnded::Missed => "missed, the server was off",
        t::HelperRunEnded::Waiting => "waited for the reader to choose something again",
        t::HelperRunEnded::Failed => "failed",
    }
}

fn whole(sentence: &t::HelperSentence) -> String {
    sentence.words.iter().map(|word| word.text.as_str()).collect()
}

fn does(page: &t::Helper) -> Vec<String> {
    page.sentences.iter().chain(&page.also).map(whole).collect()
}

fn told<const N: usize>(parts: [(&str, Json); N]) -> Told {
    let named = parts.into_iter().filter(|(_, value)| !value.is_null());
    named.map(|(name, value)| (name.to_owned(), value)).collect()
}

fn changeable(turn: &t::HelperTurn) -> Told {
    let clock = turn.kind == t::HelperTurnKind::Clock;
    let values = turn.options.iter().take(VALUES);
    let values = values.map(|one| json!({ "value": one.value, "words": one.words }));
    told([
        ("place", turn.place.as_str().into()),
        ("about", turn.title.as_str().into()),
        ("now", turn.now.as_str().into()),
        (
            "values",
            if clock {
                "any time, such as 09:30".into()
            } else {
                values.collect()
            },
        ),
        ("more", (turn.options.len() > VALUES).then_some(true).into()),
        ("may_be_empty", turn.optional.filter(|optional| *optional).into()),
    ])
}

fn overview(page: t::Helper) -> Told {
    if page.fingerprint.is_none() {
        return only_named(&page.name, "can't be read right now");
    }
    told([
        ("does", does(&page).join(" ").into()),
        ("state", state_word(page.state).into()),
        ("next", page.next.into()),
        ("name", page.name.into()),
    ])
}

fn only_named(name: &str, why: &str) -> Told {
    told([("name", name.into()), ("note", why.into())])
}

fn said_of(sentences: &[Sentence]) -> String {
    let whole = |sentence: &Sentence| sentence.iter().map(|word| word.words.as_str()).collect::<String>();
    sentences.iter().map(whole).collect::<Vec<_>>().join(" ")
}

fn drawn(sentences: &[Sentence], places: &[&str]) -> Json {
    let word = |word: &wordperch_creations_api::run::Said| {
        let changed = word.change.as_deref().is_some_and(|place| places.contains(&place));
        if changed {
            json!({ "text": word.words, "changed": true })
        } else {
            json!({ "text": word.words })
        }
    };
    let sentence = |sentence: &Sentence| sentence.iter().map(word).collect::<Json>();
    sentences.iter().map(sentence).collect()
}

fn told_apart(before: Vec<Sentence>, after: Vec<Sentence>) -> (Vec<Sentence>, Vec<Sentence>) {
    if before.len() != after.len() {
        return (before, after);
    }
    let pairs = before.into_iter().zip(after);
    pairs.filter(|(before, after)| before != after).unzip()
}

fn all_said<S: Services>(here: &Here<'_, S>, said: Said<'_>) -> Result<Vec<Sentence>> {
    let words = here.chosen_words(said, &lost(&here.own, said))?;
    let plain = S::Creations::plain(said.creation, &words, here.language);
    Ok(plain.rules.into_iter().chain(plain.shows).collect())
}

impl Asking {
    fn private<S: Services>(&self, db: &Connection, helper: &Helper) -> Result<bool> {
        let books = helper.chosen.values().filter_map(|value| match value {
            Value::Book(id) => Some(id.as_str()),
            Value::Text(_) | Value::Number(_) | Value::Day(_) | Value::YesNo(_) => None,
        });
        let books: Vec<&str> = books.collect();
        Ok(private_to_ai::<S>(db, &self.0.reader.grant.id, &books)?.contains(&true))
    }

    fn open_to_ai<S: Services>(&self, db: &Connection, id: &str) -> Result<Helper> {
        self.0.check::<S>(db)?;
        let helper = self.0.one::<S>(db, id)?;
        if self.private::<S>(db, &helper)? {
            return Err(Error::Failure(PRIVATE));
        }
        Ok(helper)
    }

    pub(in crate::api) fn names<S: Services>(&self, db: &Connection) -> Result<Vec<String>> {
        let all = S::Helpers::list(db, &self.0.reader.grant.id)?;
        Ok(all.into_iter().map(|helper| helper.name).collect())
    }

    pub(in crate::api) fn listed<S: Services>(&self, db: &Connection) -> Result<Vec<Heard>> {
        self.0.check::<S>(db)?;
        let mut all = Vec::new();
        for helper in S::Helpers::list(db, &self.0.reader.grant.id)? {
            let told = if self.private::<S>(db, &helper)? {
                only_named(&helper.name, "uses a book the reader keeps private from AI")
            } else {
                overview(self.0.page::<S>(db, &helper.id)?)
            };
            all.push(Heard {
                id: helper.id,
                name: helper.name,
                told,
            });
        }
        Ok(all)
    }

    pub(in crate::api) fn described<S: Services>(&self, db: &Connection, id: &str) -> Result<Heard> {
        let helper = self.open_to_ai::<S>(db, id)?;
        let page = self.0.page::<S>(db, id)?;
        if page.fingerprint.is_none() {
            return Err(Error::Failure(FAILED));
        }
        let mut places: Vec<Told> = Vec::new();
        for word in page.sentences.iter().chain(&page.also).flat_map(|one| &one.words) {
            if let Some(turn) = &word.turn
                && !places
                    .iter()
                    .any(|known| known.get("place").is_some_and(|place| *place == turn.place))
            {
                places.push(changeable(turn));
            }
        }
        let mut lately = Vec::new();
        for run in self.0.history::<S>(db, id)?.runs.into_iter().take(LATELY) {
            let ids: Vec<&str> = run.books.iter().map(|book| book.id.as_str()).collect();
            let hidden = private_to_ai::<S>(db, &self.0.reader.grant.id, &ids)?;
            let books = run.books.iter().zip(hidden).filter(|(_, hidden)| !hidden);
            let books: Vec<&str> = books.map(|(book, _)| book.title.as_str()).collect();
            lately.push(json!({ "when": run.when, "ended": ended_word(run.ended), "books": books }));
        }
        Ok(Heard {
            told: told([
                ("name", page.name.as_str().into()),
                ("does", does(&page).into()),
                ("state", state_word(page.state).into()),
                ("next", page.next.into()),
                ("can_change", places.into_iter().map(Json::Object).collect()),
                ("lately", lately.into()),
            ]),
            id: helper.id,
            name: page.name,
        })
    }

    pub(in crate::api) fn suggested<S: Services>(
        &self,
        db: &Connection,
        id: &str,
        changes: &[t::HelperChange],
    ) -> Result<Suggested> {
        let twice = |at: usize, change: &t::HelperChange| {
            let before = changes.iter().take(at);
            before.into_iter().any(|known| known.place == change.place)
        };
        let fits = (1..=WORDS_AT_ONCE).contains(&changes.len());
        if !fits || changes.iter().enumerate().any(|(at, change)| twice(at, change)) {
            return Err(Error::Failure(INVALID));
        }
        let helper = self.open_to_ai::<S>(db, id)?;
        let zone = zone::<S>(db, &helper.principal)?;
        let here = self.0.here::<S>(db, &zone, zone.day_of(now()));
        let made = Made::of::<S>(&helper)?;
        let from = fingerprint(&made);
        let before = all_said(&here, made.said())?;
        let made = made.turned(changes, &here.own, self.0.language)?;
        let to = fingerprint(&made);
        let (before, after) = told_apart(before, all_said(&here, made.said())?);
        if before.is_empty() && after.is_empty() {
            return Err(Error::Failure("helper_same"));
        }
        here.own.sound()?;
        let places: Vec<&str> = changes.iter().map(|change| change.place.as_str()).collect();
        let (said, then) = (said_of(&before), said_of(&after));
        let name = made.creation.name;
        Ok(Suggested {
            card: json!({
                "helper": helper.id, "example": helper.example, "name": name, "icon": made.creation.icon,
                "changes": changes, "from": from, "to": to,
                "now": drawn(&before, &places), "then": drawn(&after, &places),
                "plain": format!("“{name}”. Now: {said} With the change: {then}"),
            }),
            now: said,
            then,
            name,
        })
    }
}
