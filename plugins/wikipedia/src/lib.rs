mod article;
mod entity;
mod portrait;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use wordperch_plugin::facts::{
    Credit, CreditedText, Facts, Identifier, Person, Picture, Question, Reply, Request, Step, encoded,
};
use wordperch_plugin::{Contributions, Plugin};

pub(crate) const WIKIDATA: &str = "wikidata";
pub(crate) const OPEN_LIBRARY: &str = "openlibrary-author";

#[derive(Default)]
struct Wikipedia;

impl Plugin for Wikipedia {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

#[derive(Serialize, Deserialize)]
enum Note {
    Search,
    Entity,
    Article(Known),
    Portrait(Known),
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Known {
    id: String,
    names: Vec<String>,
    born: Option<String>,
    died: Option<String>,
    identifiers: Vec<(String, String)>,
    article: Option<String>,
    portrait: Option<String>,
    biography: Option<Text>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Text {
    body: String,
    language: String,
    link: String,
    licence: String,
    licence_link: Option<String>,
}

fn ask(address: String, note: &Note) -> Step {
    match serde_json::to_string(note) {
        Ok(note) => Request::get(address).note(note),
        Err(_) => unreadable("Wikipedia"),
    }
}

pub(crate) fn unreadable(site: &str) -> Step {
    Step::Failed(format!("{site}'s answer could not be read."))
}

fn after_the_entity(known: Known) -> Step {
    match &known.article {
        Some(title) => ask(article::address(title), &Note::Article(known)),
        None => after_the_article(known),
    }
}

fn after_the_article(known: Known) -> Step {
    match &known.portrait {
        Some(file) => ask(portrait::address(file), &Note::Portrait(known)),
        None => Step::People(vec![person(known, None)]),
    }
}

fn person(known: Known, portrait: Option<Picture>) -> Person {
    let link = known.biography.as_ref().map(|text| text.link.clone());
    let link = link.unwrap_or_else(|| format!("https://www.wikidata.org/wiki/{}", known.id));
    let mut names = known.names.into_iter();
    let mut person = Person::new(known.id, names.next().unwrap_or_default());
    person.names.extend(names);
    person.link = Some(link);
    person.born = known.born;
    person.died = known.died;
    person.identifiers = known
        .identifiers
        .into_iter()
        .map(|(kind, value)| Identifier::new(&kind, value))
        .collect();
    person.biography = known.biography.map(|text| CreditedText {
        text: text.body,
        language: Some(text.language),
        credit: Credit {
            link: Some(text.link),
            licence: Some(text.licence),
            licence_link: text.licence_link,
            creator: Some("Wikipedia contributors".to_owned()),
        },
    });
    person.portrait = portrait;
    person
}

impl Facts for Wikipedia {
    fn begin(&self, question: &Question) -> Step {
        let Question::ReadPerson(asked) = question else {
            return Step::Nothing;
        };
        match asked.kind.as_str() {
            WIKIDATA if entity::numbered(&asked.value, 'Q') => ask(entity::address(&asked.value), &Note::Entity),
            OPEN_LIBRARY if asked.value.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                ask(entity::search(&encoded(&asked.value)), &Note::Search)
            }
            _ => Step::Nothing,
        }
    }

    fn next(&self, _question: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        match serde_json::from_str(note) {
            Ok(Note::Search) => match entity::only(&reply.body) {
                Ok(Some(id)) => ask(entity::address(&id), &Note::Entity),
                Ok(None) => Step::Nothing,
                Err(step) => step,
            },
            Ok(Note::Entity) => match entity::read(&reply.body) {
                Ok(Some(known)) => after_the_entity(known),
                Ok(None) => Step::Nothing,
                Err(step) => step,
            },
            Ok(Note::Article(mut known)) => match article::read(&reply.body) {
                Ok(text) => {
                    known.biography = text;
                    after_the_article(known)
                }
                Err(step) => step,
            },
            Ok(Note::Portrait(known)) => match portrait::read(&reply.body) {
                Ok(picture) => Step::People(vec![person(known, picture)]),
                Err(step) => step,
            },
            Err(_) => unreadable("Wikipedia"),
        }
    }
}

wordperch_plugin::export!(Wikipedia, facts);
