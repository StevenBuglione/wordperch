mod article;
mod entity;
mod portrait;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wordperch_plugin::facts::{
    Credit, CreditedText, Facts, Identifier, Person, PersonLookup, Picture, Question, Reply, Request, Step, encoded,
};
use wordperch_plugin::{Contributions, Plugin};

pub(crate) const WIKIDATA: &str = "wikidata";
pub(crate) const OPEN_LIBRARY: &str = "openlibrary-author";
pub(crate) const LANGUAGES: [&str; 2] = ["en", "es"];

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
    Article(String, Known),
    Portrait(Known),
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Known {
    id: String,
    names: Vec<String>,
    born: Option<String>,
    died: Option<String>,
    identifiers: Vec<(String, String)>,
    articles: BTreeMap<String, String>,
    portrait: Option<String>,
    biographies: Vec<Text>,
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

fn article_to_read(known: &mut Known, asked: &PersonLookup) -> Option<(String, String)> {
    let wanted = asked.languages.iter().find_map(|one| known.articles.remove_entry(one));
    wanted.or_else(|| {
        let has = |language: &String| known.biographies.iter().any(|text| text.language == *language);
        let lacking = !asked.languages.iter().all(has);
        let otherwise = asked.otherwise.as_ref().filter(|_| lacking)?;
        known.articles.remove_entry(otherwise)
    })
}

fn go_on(mut known: Known, asked: &PersonLookup) -> Step {
    if let Some((language, title)) = article_to_read(&mut known, asked) {
        return ask(article::address(&language, &title), &Note::Article(language, known));
    }
    match &known.portrait {
        Some(file) => ask(portrait::address(file), &Note::Portrait(known)),
        None => Step::People(vec![person(known, None)]),
    }
}

fn person(known: Known, portrait: Option<Picture>) -> Person {
    let link = known.biographies.first().map(|text| text.link.clone());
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
    person.biographies = known.biographies.into_iter().map(credited).collect();
    person.portrait = portrait;
    person
}

fn credited(text: Text) -> CreditedText {
    CreditedText {
        text: text.body,
        language: Some(text.language),
        credit: Credit {
            link: Some(text.link),
            licence: Some(text.licence),
            licence_link: text.licence_link,
            creator: Some("Wikipedia contributors".to_owned()),
        },
    }
}

impl Facts for Wikipedia {
    fn begin(&self, question: &Question) -> Step {
        let Question::ReadPerson(asked) = question else {
            return Step::Nothing;
        };
        let asked = &asked.identifier;
        match asked.kind.as_str() {
            WIKIDATA if entity::numbered(&asked.value, 'Q') => ask(entity::address(&asked.value), &Note::Entity),
            OPEN_LIBRARY if asked.value.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                ask(entity::search(&encoded(&asked.value)), &Note::Search)
            }
            _ => Step::Nothing,
        }
    }

    fn next(&self, question: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        let Question::ReadPerson(asked) = question else {
            return Step::Nothing;
        };
        match serde_json::from_str(note) {
            Ok(Note::Search) => match entity::only(&reply.body) {
                Ok(Some(id)) => ask(entity::address(&id), &Note::Entity),
                Ok(None) => Step::Nothing,
                Err(step) => step,
            },
            Ok(Note::Entity) => match entity::read(&reply.body) {
                Ok(Some(known)) => go_on(known, asked),
                Ok(None) => Step::Nothing,
                Err(step) => step,
            },
            Ok(Note::Article(language, mut known)) => match article::read(&language, &reply.body) {
                Ok(text) => {
                    known.biographies.extend(text);
                    go_on(known, asked)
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
