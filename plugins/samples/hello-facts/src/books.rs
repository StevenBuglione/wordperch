use serde::{Deserialize, Serialize};
use wordperch_plugin::facts::{
    Book, BookIdentifier, Contributor, Credit, Fact, FactValue, Identifier, Level, Picture, Request, SeriesPlace, Step,
    encoded,
};

use crate::{AUTHOR, CATALOGUE, unreadable};

#[derive(Serialize, Deserialize)]
struct Edition {
    isbn: String,
    work: String,
    cover: Option<Cover>,
}

#[derive(Serialize, Deserialize)]
struct Cover {
    url: String,
    licence: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Work {
    id: String,
    title: String,
    authors: Vec<Author>,
    series: Option<Series>,
    first_published: Option<i32>,
    wikidata: Option<String>,
    form: Option<String>,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Series {
    name: String,
    number: Option<String>,
}

pub(crate) fn edition(body: &str) -> Step {
    let edition = match serde_json::from_str::<Edition>(body) {
        Ok(edition) => edition,
        Err(error) => return unreadable(&error),
    };
    match serde_json::to_string(&edition) {
        Ok(note) => Request::get(format!("{CATALOGUE}/works/{}", encoded(&edition.work))).note(&note),
        Err(error) => unreadable(&error),
    }
}

pub(crate) fn work(note: &str, body: &str) -> Step {
    let edition = serde_json::from_str::<Edition>(note);
    let work = serde_json::from_str::<Work>(body);
    match (edition, work) {
        (Ok(edition), Ok(work)) => Step::Books(vec![book(edition, work)]),
        (Err(error), _) | (_, Err(error)) => unreadable(&error),
    }
}

fn book(edition: Edition, work: Work) -> Book {
    let page = format!("{CATALOGUE}/works/{}", work.id);
    let mut book = Book::new(&work.id, &work.title);
    book.identifiers
        .push(BookIdentifier::new("isbn", edition.isbn, Level::Edition));
    book.identifiers
        .push(BookIdentifier::new("hello-work", work.id, Level::Work));
    book.identifiers
        .extend(work.wikidata.map(|id| BookIdentifier::new("wikidata", id, Level::Work)));
    book.authors = work.authors.into_iter().map(contributor).collect();
    book.series = work
        .series
        .map(|series| SeriesPlace {
            name: series.name,
            number: series.number,
            identifiers: Vec::new(),
        })
        .into_iter()
        .collect();
    book.first_published = work.first_published;
    book.covers = edition.cover.map(|cover| picture(&page, cover)).into_iter().collect();
    book.facts = work
        .form
        .map(|form| Fact {
            label: "Form".to_owned(),
            values: vec![FactValue::Text(form)],
        })
        .into_iter()
        .collect();
    book.link = Some(page);
    book
}

fn contributor(author: Author) -> Contributor {
    Contributor {
        name: author.name,
        role: None,
        identifiers: vec![Identifier::new(AUTHOR, author.id)],
    }
}

fn picture(page: &str, cover: Cover) -> Picture {
    let mut credit = Credit::none();
    credit.link = Some(page.to_owned());
    credit.licence = cover.licence;
    Picture {
        address: cover.url,
        width: None,
        height: None,
        credit,
    }
}
