use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_plugin::facts::{
    Facts, Identifier, KnownWork, MOST_CANDIDATES, Person, PersonQuery, Question, Reply, Request, Step, encoded,
};

use crate::OpenLibrary;

pub(crate) const AUTHOR: &str = "openlibrary-author";
pub(crate) const WORK: &str = "openlibrary-work";
const SITE: &str = "https://openlibrary.org";
const FIELDS: &str = "key,title,author_key,author_name,isbn";
const MOST_BOOKS: usize = 10;
const MOST_WORKS: usize = 20;
const BY_ISBN: &str = "isbn";
const BY_NAME: &str = "name";
const RECORD: &str = "record";
const MOVED: &str = "moved";

#[derive(Deserialize)]
struct Search {
    docs: Vec<Work>,
}

#[derive(Deserialize)]
struct Work {
    key: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author_key: Vec<String>,
    #[serde(default)]
    author_name: Vec<String>,
    #[serde(default)]
    isbn: Vec<String>,
}

#[derive(Deserialize)]
struct Kind {
    key: String,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Remote {
    One(String),
    Other(Value),
}

#[derive(Deserialize)]
struct Author {
    key: String,
    #[serde(rename = "type")]
    kind: Kind,
    location: Option<String>,
    name: Option<String>,
    #[serde(default)]
    alternate_names: Vec<String>,
    birth_date: Option<String>,
    death_date: Option<String>,
    #[serde(default)]
    remote_ids: BTreeMap<String, Remote>,
}

fn author_id(id: &str) -> Option<&str> {
    let number = id.strip_prefix("OL")?.strip_suffix('A')?;
    let fine = !number.is_empty() && number.len() <= 12 && number.bytes().all(|b| b.is_ascii_digit());
    fine.then_some(id)
}

fn read(id: &str, note: &str) -> Step {
    match author_id(id) {
        Some(id) => Request::get(format!("{SITE}/authors/{id}.json")).note(note),
        None => Step::Nothing,
    }
}

fn isbns(query: &PersonQuery) -> Vec<&str> {
    let every = query.works.iter().flat_map(|work| &work.identifiers);
    let isbns = every.filter(|one| one.kind == "isbn" && one.value.bytes().all(|b| b.is_ascii_alphanumeric()));
    isbns.map(|one| one.value.as_str()).take(MOST_BOOKS).collect()
}

fn search(query: &str, note: &str) -> Step {
    Request::get(format!(
        "{SITE}/search.json?q={}&fields={}&limit=50",
        encoded(query),
        encoded(FIELDS)
    ))
    .note(note)
}

fn by_name(query: &PersonQuery) -> Step {
    let name: String = match query.names.first() {
        Some(name) => name.chars().filter(|c| !matches!(c, '"' | '\\')).collect(),
        None => return Step::Nothing,
    };
    if name.trim().is_empty() || query.works.is_empty() {
        return Step::Nothing;
    }
    search(&format!("author:\"{}\"", name.trim()), BY_NAME)
}

fn find(query: &PersonQuery) -> Step {
    let isbns = isbns(query);
    if isbns.is_empty() {
        by_name(query)
    } else {
        search(&format!("isbn:({})", isbns.join(" OR ")), BY_ISBN)
    }
}

fn candidate(id: &str, name: &str, work: KnownWork) -> Person {
    let mut person = Person::new(id, name);
    person.identifiers.push(Identifier::new(AUTHOR, id));
    person.link = Some(format!("{SITE}/authors/{id}"));
    person.works.push(work);
    person
}

fn known(work: &Work, asked: &[&str]) -> KnownWork {
    let isbns = work.isbn.iter().filter(|isbn| asked.contains(&isbn.as_str()));
    KnownWork {
        title: work.title.clone(),
        identifiers: isbns
            .map(|isbn| Identifier::new("isbn", isbn.as_str()))
            .chain([Identifier::new(WORK, work.key.trim_start_matches("/works/"))])
            .collect(),
    }
}

fn candidates(works: &[Work], asked: &[&str]) -> Vec<Person> {
    let mut found: Vec<Person> = Vec::new();
    for work in works {
        let known = known(work, asked);
        for (id, name) in work.author_key.iter().zip(&work.author_name) {
            let room = found.len() < MOST_CANDIDATES;
            match found.iter_mut().find(|person| person.id == *id) {
                Some(person) if person.works.len() < MOST_WORKS => person.works.push(known.clone()),
                None if room && author_id(id).is_some() => {
                    found.push(candidate(id, name, known.clone()));
                }
                Some(_) | None => {}
            }
        }
    }
    found
}

fn unreadable() -> Step {
    Step::Failed("Open Library's answer could not be read.".to_owned())
}

fn found(query: &PersonQuery, note: &str, body: &str) -> Step {
    let Ok(answer) = serde_json::from_str::<Search>(body) else {
        return unreadable();
    };
    let people = candidates(&answer.docs, &isbns(query));
    if !people.is_empty() {
        return Step::People(people);
    }
    if note == BY_ISBN { by_name(query) } else { Step::Nothing }
}

fn year(text: Option<&str>) -> Option<String> {
    let text = text?;
    if text.to_ascii_lowercase().contains("bc") || text.contains(['?', '/']) || text.contains("B.C") {
        return None;
    }
    let numbers = text.split(|c: char| !c.is_ascii_digit());
    let mut years = numbers.filter(|number| number.len() == 4);
    let year = years.next()?;
    years.next().is_none().then(|| year.to_owned())
}

fn kind(site: &str) -> Option<&'static str> {
    Some(match site {
        "wikidata" => "wikidata",
        "viaf" => "viaf",
        "isni" => "isni",
        "goodreads" => "goodreads-author",
        "librarything" => "librarything-author",
        "project_gutenberg" => "gutenberg-author",
        "bookbrainz" => "bookbrainz-author",
        "musicbrainz" => "musicbrainz-artist",
        "lc_naf" => "lccn-name",
        _ => return None,
    })
}

fn person(note: &str, asked: &Identifier, body: &str) -> Step {
    let Ok(author) = serde_json::from_str::<Author>(body) else {
        return unreadable();
    };
    if author.kind.key == "/type/redirect" {
        let next = author.location.as_deref().and_then(|to| to.strip_prefix("/authors/"));
        return match next {
            Some(id) if note == RECORD => read(id, MOVED),
            _ => Step::Nothing,
        };
    }
    let id = author.key.trim_start_matches("/authors/");
    let Some(name) = author.name.filter(|_| author.kind.key == "/type/author") else {
        return Step::Nothing;
    };
    let mut person = Person::new(id, name);
    person.names.extend(author.alternate_names);
    person.link = Some(format!("{SITE}/authors/{id}"));
    person.born = year(author.birth_date.as_deref());
    person.died = year(author.death_date.as_deref());
    person.identifiers.push(Identifier::new(AUTHOR, id));
    if asked.value != id {
        person.identifiers.push(asked.clone());
    }
    for (site, remote) in author.remote_ids {
        if let (Some(kind), Remote::One(value)) = (kind(&site), remote) {
            person.identifiers.push(Identifier::new(kind, value));
        }
    }
    Step::People(vec![person])
}

impl Facts for OpenLibrary {
    fn begin(&self, question: &Question) -> Step {
        match question {
            Question::ReadPerson(asked) if asked.identifier.kind == AUTHOR => read(&asked.identifier.value, RECORD),
            Question::FindPeople(query) => find(query),
            Question::ReadPerson(_) | Question::ReadBook(_) | Question::FindBooks(_) => Step::Nothing,
        }
    }

    fn next(&self, question: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        match question {
            Question::ReadPerson(asked) => person(note, &asked.identifier, &reply.body),
            Question::FindPeople(query) => found(query, note, &reply.body),
            Question::ReadBook(_) | Question::FindBooks(_) => Step::Nothing,
        }
    }
}

#[cfg(test)]
mod tests;
