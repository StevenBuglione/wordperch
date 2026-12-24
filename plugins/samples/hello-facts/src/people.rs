use std::collections::BTreeMap;

use serde::Deserialize;
use wordperch_plugin::facts::{Credit, CreditedText, Fact, FactValue, Identifier, KnownWork, Person, Picture, Step};

use crate::{AUTHOR, CATALOGUE, unreadable};

#[derive(Deserialize)]
struct Authors {
    authors: Vec<Author>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Author {
    id: String,
    name: String,
    sort_name: Option<String>,
    #[serde(default)]
    pen_names: Vec<String>,
    born: Option<String>,
    died: Option<String>,
    biography: Option<Biography>,
    portrait: Option<Portrait>,
    #[serde(default)]
    ids: BTreeMap<String, String>,
    #[serde(default)]
    works: Vec<Work>,
    birthplace: Option<String>,
}

#[derive(Deserialize)]
struct Biography {
    text: String,
    licence: Option<String>,
}

#[derive(Deserialize)]
struct Portrait {
    url: String,
    licence: Option<String>,
    creator: Option<String>,
}

#[derive(Deserialize)]
struct Work {
    title: String,
    isbn: Option<String>,
}

pub(crate) fn one(body: &str) -> Step {
    match serde_json::from_str::<Author>(body) {
        Ok(author) => Step::People(vec![person(author)]),
        Err(error) => unreadable(&error),
    }
}

pub(crate) fn several(body: &str) -> Step {
    match serde_json::from_str::<Authors>(body) {
        Ok(found) if found.authors.is_empty() => Step::Nothing,
        Ok(found) => Step::People(found.authors.into_iter().take(10).map(person).collect()),
        Err(error) => unreadable(&error),
    }
}

fn person(author: Author) -> Person {
    let page = format!("{CATALOGUE}/authors/{}", author.id);
    let mut person = Person::new(&author.id, &author.name);
    person.names.extend(author.pen_names);
    person.sort_name = author.sort_name;
    person.born = author.born;
    person.died = author.died;
    person.identifiers.push(Identifier::new(AUTHOR, author.id));
    person.identifiers.extend(
        author
            .ids
            .into_iter()
            .map(|(kind, value)| Identifier::new(&kind, value)),
    );
    person.works = author.works.into_iter().map(known_work).collect();
    person
        .biographies
        .extend(author.biography.map(|biography| CreditedText {
            text: biography.text,
            language: Some("en".to_owned()),
            credit: credit(&page, biography.licence, None),
        }));
    person.portrait = author.portrait.map(|portrait| Picture {
        address: portrait.url,
        width: None,
        height: None,
        credit: credit(&page, portrait.licence, portrait.creator),
    });
    person.facts = author
        .birthplace
        .map(|place| Fact {
            label: "Born in".to_owned(),
            values: vec![FactValue::Text(place)],
        })
        .into_iter()
        .collect();
    person.link = Some(page);
    person
}

fn known_work(work: Work) -> KnownWork {
    KnownWork {
        title: work.title,
        identifiers: work
            .isbn
            .map(|isbn| Identifier::new("isbn", isbn))
            .into_iter()
            .collect(),
    }
}

fn credit(page: &str, licence: Option<String>, creator: Option<String>) -> Credit {
    let mut credit = Credit::none();
    credit.link = Some(page.to_owned());
    credit.licence = licence;
    credit.creator = creator;
    credit
}
