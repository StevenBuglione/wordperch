#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use serde_json::{Value, json};
use wordperch_plugin::contract::{self, Finding, facts as checks};
use wordperch_plugin::facts::{
    Book, BookIdentifier, Contributor, Credit, CreditedText, Fact, FactValue, Facts, Identifier, KnownWork, Level,
    Person, Picture, Question, Reply, Request, SeriesPlace, Step, encoded,
};
use wordperch_plugin::manifest::Manifest;
use wordperch_plugin::test_host::{Recorded, TestHost};
use wordperch_plugin::{Contributions, Plugin, settings};

const ADDRESS: &str = "https://catalogue.example.org/7";

fn manifest() -> Value {
    json!({"id": "a-source", "name": "A source", "version": "1.0.0", "api": 2, "apiMinor": 8,
        "permissions": ["network:catalogue.example.org"],
        "settings": [{"key": "token", "label": "Key", "type": "SECRET"}],
        "provides": [{"contract": "facts", "version": 1}],
        "facts": {
            "people": {"reads": ["own-author"], "finds": true,
                "supplies": ["biography", "portrait", "years", "sortName", "identifiers", "facts"]},
            "books": {"reads": ["isbn"], "supplies": ["title", "subtitle", "authors", "series", "published",
                "firstPublished", "language", "publisher", "pages", "subjects", "identifiers"]},
            "perMinute": 60,
            "key": {"setting": "token", "host": "catalogue.example.org", "header": "Authorization", "before": "Bearer "}},
        "data": {"sends": "Names", "to": "The catalogue", "kept": "Nothing", "paidBy": "NOBODY", "signIn": "OWNER_KEY"}})
}

fn problems(change: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut manifest = manifest();
    change(&mut manifest);
    Manifest::parse(&manifest.to_string()).expect("a manifest").problems()
}

fn credit(page: &str, licence: &str) -> Credit {
    Credit {
        link: Some(page.to_owned()),
        licence: Some(licence.to_owned()),
        licence_link: None,
        creator: Some("C. Andras".to_owned()),
    }
}

fn person() -> Person {
    let mut person = Person::new("7", "Jane Austen");
    person.names.push("A Lady".to_owned());
    person.works = vec![KnownWork {
        title: "Emma".to_owned(),
        identifiers: vec![Identifier::new("isbn", "9780141439587")],
    }];
    person.sort_name = Some("Austen, Jane".to_owned());
    person.link = Some(ADDRESS.to_owned());
    person.identifiers = vec![
        Identifier::new("own-author", "7"),
        Identifier::new("wikidata", "Q36322"),
    ];
    person.born = Some("1775-12-16".to_owned());
    person.died = Some("1817-07-18".to_owned());
    person.biographies.push(CreditedText {
        text: "English novelist.".to_owned(),
        language: Some("en".to_owned()),
        credit: credit(ADDRESS, "CC BY-SA 4.0"),
    });
    person.portrait = Some(Picture {
        address: "https://catalogue.example.org/7.jpg".to_owned(),
        width: Some(600),
        height: Some(800),
        credit: credit(ADDRESS, "Public domain"),
    });
    person.facts = vec![Fact {
        label: "Born in".to_owned(),
        values: vec![FactValue::Text("Steventon".to_owned())],
    }];
    person
}

fn book() -> Book {
    let mut book = Book::new("1", "Emma");
    book.subtitle = Some("A Novel".to_owned());
    book.credit = credit(ADDRESS, "CC0");
    book.identifiers = vec![
        BookIdentifier::new("isbn", "9780141439587", Level::Edition),
        BookIdentifier::new("wikidata", "Q223880", Level::Work),
    ];
    book.authors = vec![Contributor {
        name: "Jane Austen".to_owned(),
        role: None,
        identifiers: vec![Identifier::new("own-author", "7")],
    }];
    book.series = vec![SeriesPlace {
        name: "The novels".to_owned(),
        number: Some("4".to_owned()),
        identifiers: Vec::new(),
    }];
    book.published = Some("2003-05-06".to_owned());
    book.first_published = Some(1815);
    book.language = Some("en".to_owned());
    book.publisher = Some("Penguin".to_owned());
    book.pages = Some(474);
    book.subjects = vec!["Fiction".to_owned()];
    book
}

#[derive(Default)]
struct Source;

impl Plugin for Source {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl Facts for Source {
    fn begin(&self, question: &Question) -> Step {
        assert_eq!(settings::get("token"), None, "the plugin never sees its key");
        match question {
            Question::ReadPerson(_) | Question::FindPeople(_) => Request::get(ADDRESS).note("person"),
            Question::ReadBook(_) | Question::FindBooks(_) => Request::post(ADDRESS, "{}", "text/plain").note("book"),
        }
    }

    fn next(&self, _: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        match (note, reply.body.as_str()) {
            ("person", "found") => Step::People(vec![person()]),
            ("person", "bare") => Step::People(vec![Person::new("7", " ")]),
            ("person", "unlisted") => {
                let mut person = person();
                person.identifiers = vec![Identifier::new("Own Author", "7")];
                Step::People(vec![person])
            }
            ("book", "found") => Step::Books(vec![book()]),
            (_, "round") => Request::get(ADDRESS).note(note),
            _ => Step::Failed("unreadable".to_owned()),
        }
    }
}

fn answering(body: &str) -> TestHost<Source> {
    TestHost::new(&manifest().to_string())
        .with_setting("token", "secret")
        .with_answer(Recorded::get(ADDRESS, 200, body))
        .with_answer(Recorded::post(ADDRESS, 200, body))
}

fn host() -> TestHost<Source> {
    answering("found")
}

fn author() -> Question {
    Question::ReadPerson(Identifier::new("own-author", "7").into())
}

fn novel() -> Question {
    Question::ReadBook(Identifier::new("isbn", "9780141439587"))
}

wordperch_plugin::facts_contract!(host, author, novel);

fn found(host: fn() -> TestHost<Source>, question: fn() -> Question) -> Finding {
    contract::run("facts", || checks::it_answers_what_was_asked(host, &[question])).expect_err("a finding")
}

#[test]
fn the_contract_explains_what_is_wrong() {
    assert!(found(|| answering("bare"), author).problem.contains("no name"));
    assert!(found(|| answering("unlisted"), author).problem.contains("Own Author"));
    assert!(found(|| answering("nonsense"), author).problem.contains("unreadable"));
    assert!(found(|| answering("round"), author).problem.contains("8 requests"));
    let unlisted = || {
        let mut manifest = manifest();
        manifest["facts"]["books"]["supplies"] = json!(["title"]);
        TestHost::new(&manifest.to_string()).with_answer(Recorded::post(ADDRESS, 200, "found"))
    };
    assert!(found(unlisted, novel).problem.contains("subtitle"));
    let unread = || Question::ReadPerson(Identifier::new("viaf", "1").into());
    assert!(checks::the_manifest_declares_it(host, &[unread]).is_err());
}

#[test]
fn a_manifest_says_what_it_can_look_up_and_how_fast() {
    assert_eq!(problems(|_| {}), Vec::<String>::new());
    let one = |change: fn(&mut Value), part: &str| {
        let found = problems(change);
        assert!(found.iter().any(|problem| problem.contains(part)), "{part}: {found:?}");
    };
    one(|m| m["apiMinor"] = json!(7), "\"apiMinor\": 8");
    one(|m| m["provides"] = json!([]), "'facts' in provides");
    one(|m| m["permissions"] = json!([]), "'network:' permission");
    one(|m| m["facts"]["perMinute"] = json!(0), "facts.perMinute");
    one(|m| m["facts"]["perDay"] = json!(0), "facts.perDay");
    one(|m| m["facts"]["people"]["reads"] = json!(["ISBN 13"]), "'ISBN 13'");
    one(
        |m| m["facts"]["people"]["supplies"] = json!(["shoe size"]),
        "'shoe size'",
    );
    one(|m| m["facts"]["books"]["reads"] = json!([]), "facts.books needs reads");
    one(
        |m| m["facts"]["key"]["host"] = json!("elsewhere.example"),
        "facts.key.host",
    );
    one(|m| m["facts"]["key"]["query"] = json!("api_key"), "not both");
    one(|m| m["facts"]["key"]["setting"] = json!("other"), "facts.key.setting");
    one(|m| m["settings"][0]["type"] = json!("TEXT"), "type SECRET");
    one(
        |m| {
            let facts = m["facts"].as_object_mut().expect("a section");
            facts.remove("people");
            facts.remove("books");
        },
        "people, books or both",
    );
    one(|m| m["facts"] = Value::Null, "needs a facts section");
}

#[test]
fn what_goes_in_an_address_is_encoded() {
    assert_eq!(encoded("Brontë & co/1~"), "Bront%C3%AB%20%26%20co%2F1~");
}
