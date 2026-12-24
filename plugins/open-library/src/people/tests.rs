use wordperch_plugin::test_host::{Recorded, TestHost};

use super::*;

const AUSTEN: &str = r#"{"type":{"key":"/type/author"},"key":"/authors/OL21594A","name":"Jane Austen",
    "alternate_names":["Austen, Jane, 1775-1817"],"birth_date":"December 16, 1775","death_date":"July 18, 1817",
    "bio":{"type":"/type/text","value":"Jane Austen was an English writer."},"photos":[15214274],
    "remote_ids":{"wikidata":"Q36322","viaf":"102333412","amazon":"B000APWOKO"}}"#;
const FOUND: &str = r#"{"numFound":2,"docs":[
    {"key":"/works/OL66554W","title":"Pride and Prejudice","author_key":["OL21594A"],"author_name":["Jane Austen"],
     "isbn":["9780141439518","1111111111"]},
    {"key":"/works/OL66513W","title":"Emma","author_key":["OL21594A","OL9A"],"author_name":["Jane Austen","An Editor"],
     "isbn":["9780141439587"]}]}"#;
const NAMESAKES: &str = r#"{"docs":[
    {"key":"/works/OL1W","title":"A Book of Roads","author_key":["OL1A"],"author_name":["John Smith"]},
    {"key":"/works/OL2W","title":"A Book of Rivers","author_key":["OL2A"],"author_name":["John Smith"]}]}"#;

fn searched(query: &str) -> String {
    format!(
        "https://openlibrary.org/search.json?q={}&fields=key%2Ctitle%2Cauthor_key%2Cauthor_name%2Cisbn&limit=50",
        encoded(query)
    )
}

fn host() -> TestHost<OpenLibrary> {
    TestHost::new(include_str!("../../plugin.json"))
        .with_answer(Recorded::get(
            "https://openlibrary.org/authors/OL21594A.json",
            200,
            AUSTEN,
        ))
        .with_answer(Recorded::get(
            "https://openlibrary.org/authors/OL7A.json",
            200,
            r#"{"type":{"key":"/type/redirect"},"key":"/authors/OL7A","location":"/authors/OL21594A"}"#,
        ))
        .with_answer(Recorded::get(
            "https://openlibrary.org/authors/OL8A.json",
            200,
            r#"{"type":{"key":"/type/delete"},"key":"/authors/OL8A"}"#,
        ))
        .with_answer(Recorded::get(
            &searched("isbn:(9780141439518 OR 9780141439587)"),
            200,
            FOUND,
        ))
        .with_answer(Recorded::get(&searched("isbn:(9780000000002)"), 200, r#"{"docs":[]}"#))
        .with_answer(Recorded::get(&searched("author:\"John Smith\""), 200, NAMESAKES))
}

fn work(title: &str, isbn: Option<&str>) -> KnownWork {
    KnownWork {
        title: title.to_owned(),
        identifiers: isbn.map(|isbn| Identifier::new("isbn", isbn)).into_iter().collect(),
    }
}

fn find_austen() -> Question {
    Question::FindPeople(PersonQuery {
        names: vec!["Jane Austen".to_owned()],
        works: vec![
            work("Pride and Prejudice", Some("9780141439518")),
            work("Emma", Some("9780141439587")),
        ],
    })
}

fn read_austen() -> Question {
    Question::ReadPerson(Identifier::new(AUTHOR, "OL21594A").into())
}

wordperch_plugin::facts_contract!(host, read_austen, find_austen);

fn people(question: &Question) -> Vec<Person> {
    match host().ask(question) {
        Step::People(people) => people,
        step @ (Step::Ask(_) | Step::Books(_) | Step::Nothing | Step::Busy(_) | Step::Failed(_)) => panic!("{step:?}"),
    }
}

#[test]
fn a_record_has_years_and_other_sources_identifiers_but_no_text_of_unknown_terms() {
    let found = people(&read_austen()).remove(0);
    assert_eq!(
        (found.born.as_deref(), found.died.as_deref()),
        (Some("1775"), Some("1817"))
    );
    assert!(found.identifiers.contains(&Identifier::new("wikidata", "Q36322")));
    assert_eq!((found.biographies.len(), found.portrait), (0, None));
}

#[test]
fn a_record_that_moved_is_followed_and_a_deleted_one_is_nothing() {
    let moved = Question::ReadPerson(Identifier::new(AUTHOR, "OL7A").into());
    let found = people(&moved).remove(0);
    assert_eq!(found.id, "OL21594A");
    assert!(found.identifiers.contains(&Identifier::new(AUTHOR, "OL7A")));
    for gone in ["OL8A", "../search", "OLA"] {
        let gone = Question::ReadPerson(Identifier::new(AUTHOR, gone).into());
        assert_eq!(host().ask(&gone), Step::Nothing);
    }
}

#[test]
fn everybody_named_on_the_books_is_a_candidate_with_the_books_they_share() {
    let found = people(&find_austen());
    assert_eq!(
        found.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(),
        ["OL21594A", "OL9A"]
    );
    assert_eq!(found[0].works.len(), 2);
    assert_eq!(
        found[0].works[0].identifiers[0],
        Identifier::new("isbn", "9780141439518")
    );
    assert_eq!(
        found[0].works[0].identifiers.len(),
        2,
        "only the ISBNs that were asked about"
    );
}

#[test]
fn a_book_open_library_doesnt_know_leads_to_a_search_by_name() {
    let query = |isbn| {
        Question::FindPeople(PersonQuery {
            names: vec!["John Smith".to_owned()],
            works: vec![work("A Book of Rivers", isbn)],
        })
    };
    for question in [query(Some("9780000000002")), query(None)] {
        assert_eq!(people(&question).len(), 2);
    }
}

#[test]
fn a_year_is_taken_only_when_there_is_one() {
    for (text, expected) in [
        ("16 December 1775", Some("1775")),
        ("1775", Some("1775")),
        ("c. 1775", Some("1775")),
        ("1775 or 1776", None),
        ("43 BC", None),
        ("1775?", None),
        ("", None),
    ] {
        assert_eq!(year(Some(text)).as_deref(), expected, "{text}");
    }
}
