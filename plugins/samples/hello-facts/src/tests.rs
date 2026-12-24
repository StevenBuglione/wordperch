use wordperch_plugin::facts::{Identifier, KnownWork, PersonQuery, Question, Step};
use wordperch_plugin::test_host::{Recorded, TestHost};

use crate::HelloFacts;

const AUSTEN: &str = r#"{
    "id": "7", "name": "Jane Austen", "sortName": "Austen, Jane",
    "born": "1775-12-16", "died": "1817-07-18", "birthplace": "Steventon",
    "biography": {"text": "English novelist.", "licence": "CC BY-SA 4.0"},
    "portrait": {"url": "https://catalogue.example.org/portraits/7.jpg", "licence": "CC0 1.0"},
    "ids": {"wikidata": "Q36322"},
    "works": [{"title": "Emma", "isbn": "9780141439587"}]
}"#;

const DARWINS: &str = r#"{"authors": [
    {"id": "11", "name": "Charles Darwin", "born": "1809-02-12", "died": "1882-04-19",
     "works": [{"title": "On the Origin of Species", "isbn": "9780140439120"}]},
    {"id": "12", "name": "Charles Darwin", "born": "1758-09-03", "died": "1778-05-15"}
]}"#;

const EDITION: &str = r#"{
    "isbn": "9780141439518", "work": "w1",
    "cover": {"url": "https://catalogue.example.org/covers/w1.jpg", "licence": "CC0 1.0"}
}"#;

const WORK: &str = r#"{
    "id": "w1", "title": "Pride and Prejudice", "firstPublished": 1813, "form": "Novel",
    "authors": [{"id": "7", "name": "Jane Austen"}], "wikidata": "Q170583"
}"#;

fn host() -> TestHost<HelloFacts> {
    TestHost::new(include_str!("../plugin.json"))
        .with_answer(Recorded::get("https://catalogue.example.org/authors/7", 200, AUSTEN))
        .with_answer(Recorded::get(
            "https://catalogue.example.org/authors?q=Charles%20Darwin",
            200,
            DARWINS,
        ))
        .with_answer(Recorded::get(
            "https://catalogue.example.org/isbn/9780141439518",
            200,
            EDITION,
        ))
        .with_answer(Recorded::get("https://catalogue.example.org/works/w1", 200, WORK))
}

fn question() -> Question {
    Question::ReadBook(Identifier::new("isbn", "9780141439518"))
}

fn author() -> Question {
    Question::ReadPerson(Identifier::new("hello-author", "7").into())
}

wordperch_plugin::facts_contract!(host, question, author);

#[test]
fn an_author_is_read_by_identifier() {
    let step = host().ask(&author());
    assert!(matches!(&step, Step::People(people) if people.len() == 1
        && people[0].sort_name.as_deref() == Some("Austen, Jane")
        && people[0].born.as_deref() == Some("1775-12-16")
        && people[0].portrait.is_some()
        && people[0].identifiers.contains(&Identifier::new("wikidata", "Q36322"))));
}

#[test]
fn both_people_of_one_name_are_given() {
    let query = PersonQuery {
        names: vec!["Charles Darwin".to_owned()],
        works: vec![KnownWork {
            title: "On the Origin of Species".to_owned(),
            identifiers: Vec::new(),
        }],
    };
    let step = host().ask(&Question::FindPeople(query));
    assert!(matches!(&step, Step::People(people)
        if people.iter().map(|person| person.id.as_str()).eq(["11", "12"])));
}

#[test]
fn a_book_takes_the_edition_and_then_the_work() {
    let step = host().ask(&question());
    assert!(matches!(&step, Step::Books(books) if books.len() == 1
        && books[0].title.as_deref() == Some("Pride and Prejudice")
        && books[0].first_published == Some(1813)
        && books[0].covers.len() == 1
        && books[0].authors.iter().any(|author| author.name == "Jane Austen")));
}
