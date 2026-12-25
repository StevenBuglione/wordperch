use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use wordperch_sources_api::records::{
    BookIdentifier, BookRecord, Contributor, Credit, CreditedText, Fact, FactValue, Level, PersonRecord, Question,
    SeriesPlace,
};
use wordperch_sources_api::source::{About, Answer, Answered, Introduction, Pending, Source};
use wordperch_sources_api::{Installed, Sources as _};

use super::fitting::with_two_shared;
use super::keeping::field;
use super::*;
use crate::api::adding::looking::round;

const ISBN: &str = "9780306406157";

#[derive(Debug)]
struct Shelf {
    introduction: Introduction,
    records: Mutex<Vec<BookRecord>>,
    asked: Mutex<Vec<Question>>,
    down: AtomicBool,
}

fn shelf(id: &str, reads: &[&str], finds: bool, records: Vec<BookRecord>) -> Arc<Shelf> {
    Arc::new(Shelf {
        introduction: Introduction {
            id: id.to_owned(),
            name: format!("The {id}"),
            version: "1.0.0".to_owned(),
            books: Some(About {
                reads: reads.iter().map(|kind| (*kind).to_owned()).collect(),
                finds,
                ..About::default()
            }),
            ..Introduction::default()
        },
        records: Mutex::new(records),
        asked: Mutex::default(),
        down: AtomicBool::new(false),
    })
}

impl Shelf {
    fn answer(&self, question: &Question) -> Answer<Vec<BookRecord>> {
        if self.down.load(Ordering::Relaxed) {
            return Answer::Failed("It is down.".to_owned());
        }
        let has = |record: &BookRecord| match question {
            Question::ReadBook(asked) => {
                let mut numbers = record.identifiers.iter();
                numbers.any(|one| one.kind == asked.kind && one.value == asked.value)
            }
            Question::FindBooks(_) | Question::ReadPerson(_) | Question::FindPeople(_) => true,
        };
        let known = self.records.lock().unwrap().clone();
        let found: Vec<BookRecord> = known.into_iter().filter(has).collect();
        if found.is_empty() {
            Answer::Nothing
        } else {
            Answer::Found(found)
        }
    }

    fn asked(&self) -> Vec<Question> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

impl Source for Shelf {
    fn introduction(&self) -> &Introduction {
        &self.introduction
    }

    fn people<'a>(&'a self, _: &'a Question, _: u32) -> Pending<'a, Answered<Vec<PersonRecord>>> {
        Box::pin(async {
            Answered {
                answer: Answer::Nothing,
                requests: 0,
            }
        })
    }

    fn books<'a>(&'a self, question: &'a Question, _: u32) -> Pending<'a, Answered<Vec<BookRecord>>> {
        self.asked.lock().unwrap().push(question.clone());
        let answer = self.answer(question);
        Box::pin(async move { Answered { answer, requests: 1 } })
    }

    fn picture<'a>(&'a self, _: &'a str, _: u32) -> Pending<'a, Answered<Vec<u8>>> {
        Box::pin(async {
            Answered {
                answer: Answer::Nothing,
                requests: 0,
            }
        })
    }
}

fn record(id: &str, title: &str, author: &str) -> BookRecord {
    BookRecord {
        id: id.to_owned(),
        title: Some(title.to_owned()),
        authors: vec![Contributor {
            name: author.to_owned(),
            ..Contributor::default()
        }],
        identifiers: vec![BookIdentifier {
            kind: "shelf".to_owned(),
            value: id.to_owned(),
            level: Level::Edition,
        }],
        ..BookRecord::default()
    }
}

fn road(id: &str) -> BookRecord {
    let mut record = record(id, "The Lantern Road", "Mara Ellison");
    record.identifiers.push(BookIdentifier {
        kind: "isbn".to_owned(),
        value: ISBN.to_owned(),
        level: Level::Edition,
    });
    record.link = Some(format!("https://shelf.test/{id}"));
    record.series = vec![SeriesPlace {
        name: "The River Gate".to_owned(),
        number: Some("4".to_owned()),
        ..SeriesPlace::default()
    }];
    record.description = Some(CreditedText {
        text: "A lamp goes out.".to_owned(),
        language: Some("en".to_owned()),
        credit: Credit {
            licence: Some("CC0".to_owned()),
            ..Credit::default()
        },
    });
    record.facts = vec![Fact {
        label: "Hours".to_owned(),
        values: vec![FactValue::Number(9.5)],
    }];
    record
}

impl Home {
    async fn turns_on(&self, shelves: &[&Arc<Shelf>]) {
        let installed: Vec<Installed> = shelves
            .iter()
            .map(|one| Installed {
                id: one.introduction.id.clone(),
                name: one.introduction.name.clone(),
                on: true,
                asks: Vec::new(),
            })
            .collect();
        for one in &installed {
            wordperch_sources::Sources::agree(&self.house.db, &one.id, &[]).unwrap();
        }
        wordperch_sources::Sources::installed(&self.house.db, &installed).unwrap();
        let mut asked: Vec<Arc<dyn Source>> = Vec::new();
        for one in shelves {
            asked.push(Arc::<Shelf>::clone(one));
        }
        let looking = &self.house.server.adding.looking;
        *looking.made_up.lock().unwrap() = asked;
        looking.sources_changed();
        self.looks().await;
    }

    fn rows(&self) -> [i64; 3] {
        let found = " WHERE source NOT IN ('file','library')";
        [("book_answer", ""), ("book_lookup", ""), ("book_record", found)].map(|(table, which)| {
            let count = format!("SELECT COUNT(*) FROM {table}{which}");
            self.house.db.query_row(&count, [], |r| r.get(0)).unwrap()
        })
    }

    async fn looks(&self) {
        round(&self.house.server).await.unwrap();
    }

    async fn now(&self, who: &str, item: &Value) -> Value {
        self.get(who, &format!("{PATH}/{}", text(item, "id"))).await
    }

    async fn details(&self, who: &str, item: &Value) -> Value {
        self.get(who, &format!("{PATH}/{}/details", text(item, "id"))).await
    }

    async fn says(&self, who: &str, item: &Value, body: Value) -> Reply {
        let path = format!("{PATH}/{}/answer", text(item, "id"));
        self.ask(who, "PUT", &path, body).await
    }

    async fn searches(&self, who: &str, item: &Value, body: Value) -> Reply {
        let path = format!("{PATH}/{}/search", text(item, "id"));
        self.ask(who, "POST", &path, body).await
    }
}

fn plain(more: &str) -> Vec<u8> {
    volume("The Lantern Road", "Mara Ellison", None, more)
}

fn with_isbn() -> Vec<u8> {
    plain(&format!("<dc:identifier>urn:isbn:{ISBN}</dc:identifier>"))
}

fn lookup(identity: &str, filling: bool) -> Value {
    json!({ "identity": identity, "filling": filling })
}

#[tokio::test]
async fn nothing_is_said_about_lookups_while_no_source_is_on() {
    let home = Home::new().await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    assert_eq!(home.now(&home.bea, &item).await["lookup"], Value::Null);
    assert_eq!(home.get(&home.bea, PATH).await["mayLookUp"], Value::Null);
    home.turns_on(&[&shelf("shelf", &["isbn"], true, Vec::new())]).await;
    assert_eq!(home.get(&home.bea, PATH).await["mayLookUp"], true);
}

#[tokio::test]
async fn a_book_found_by_its_number_gets_what_is_missing_and_then_joins_its_series() {
    let home = with_two_shared().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.turns_on(&[&source]).await;
    source.asked();

    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    assert_eq!(
        (&item["state"], &item["lookup"]),
        (&json!("added"), &lookup("looking", false))
    );
    assert_eq!(item["fitted"], Value::Null);
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["lookup"], lookup("certain", false));
    assert_eq!(
        item["fitted"]["changes"][0]["series"]["name"], "The River Gate",
        "{item}"
    );
    assert_eq!(item["fitted"]["changes"][0]["number"], 4.0);

    let details = home.details(&home.bea, &item).await;
    let source_wire = json!({
        "kind": "source", "id": "shelf", "name": "The shelf", "link": "https://shelf.test/s1",
    });
    assert_eq!(field(&details, "title")["source"], json!({ "kind": "file" }));
    for (name, value) in [("description", json!("A lamp goes out.")), ("Hours", json!(9.5))] {
        assert_eq!(field(&details, name)["value"], value);
        assert_eq!(field(&details, name)["source"], source_wire);
    }
    assert_eq!(field(&details, "Hours")["editable"], false);
    assert_eq!(source.asked().len(), 1);
    home.looks().await;
    assert_eq!(source.asked(), Vec::new());
}

#[tokio::test]
async fn an_edit_stays_on_top_and_going_back_to_the_file_takes_everything_off_for_good() {
    let home = Home::new().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.turns_on(&[&source]).await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    let path = format!("{PATH}/{}/details/description", text(&item, "id"));
    let edited = home.ask(&home.bea, "PUT", &path, json!({ "value": "Mine." })).await;
    assert_eq!(edited.status, 200, "{}", edited.body);
    home.looks().await;
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "description")["value"], "Mine.");
    assert_eq!(field(&details, "series")["value"], "The River Gate");

    let path = format!("{PATH}/{}/lookup", text(&item, "id"));
    let left = home.ask(&home.bea, "DELETE", &path, Value::Null).await;
    assert_eq!(
        (left.status, &left.body["lookup"]),
        (200, &Value::Null),
        "{}",
        left.body
    );
    home.looks().await;
    let details = home.details(&home.bea, &item).await;
    let names: Vec<&str> = details["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| text(one, "field"))
        .collect();
    assert_eq!(names, ["title", "authors", "language"]);

    let asked = home.ask(&home.bea, "POST", &path, Value::Null).await;
    assert_eq!(asked.body["lookup"], lookup("looking", false), "{}", asked.body);
    home.looks().await;
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "description")["value"], "A lamp goes out.");
}

#[tokio::test]
async fn a_doubt_about_the_record_is_the_only_question_and_its_answer_fills_the_book() {
    let home = Home::new().await;
    let other = record("s2", "The Lantern Road", "Mara Ellison");
    let source = shelf("shelf", &["shelf"], true, vec![road("s1"), other]);
    home.turns_on(&[&source]).await;
    let gate = volume("The Salt Door", "Mara Ellison", Some(("The River Gate", "1")), "");
    home.add(&home.ada, "one.epub", &gate).await;
    let item = home.add(&home.bea, "a.epub", &plain("")).await;
    assert_eq!(item["question"], Value::Null, "{item}");
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["lookup"], lookup("asking", false));
    let question = &item["question"];
    assert_eq!(
        (&question["about"], &question["subject"]),
        (&json!("record"), &json!("The Lantern Road"))
    );
    let candidates = question["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(
        (&candidates[0]["source"], &candidates[0]["number"]),
        (&json!("The shelf"), &json!(4.0))
    );

    let id = text(question, "id");
    let wrong = home
        .says(&home.bea, &item, json!({ "question": id, "candidate": "r9" }))
        .await;
    assert_eq!((wrong.status, text(&wrong.body, "code")), (422, "invalid_answer"));
    let chosen = json!({ "question": id, "candidate": candidates[0]["id"] });
    let stranger = home.says(&home.ada, &item, chosen.clone()).await;
    assert_eq!(stranger.status, 404);
    let answered = home.says(&home.bea, &item, chosen.clone()).await;
    assert_eq!(
        (answered.status, &answered.body["question"]),
        (200, &Value::Null),
        "{}",
        answered.body
    );
    assert_eq!(answered.body["lookup"]["identity"], "certain");
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "description")["value"], "A lamp goes out.");
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(
        (&item["lookup"], &item["question"]),
        (&lookup("certain", false), &Value::Null)
    );
    let again = home.says(&home.bea, &item, chosen).await;
    assert_eq!((again.status, text(&again.body, "code")), (409, "question_changed"));
}

#[tokio::test]
async fn after_none_of_them_a_search_by_hand_can_still_say_which_book_it_is() {
    let home = Home::new().await;
    let source = shelf(
        "shelf",
        &["shelf", "isbn"],
        true,
        vec![road("s1"), record("s2", "The Lantern Road", "Mara Ellison")],
    );
    let quiet = shelf("quiet", &["shelf"], true, Vec::new());
    quiet.down.store(true, Ordering::Relaxed);
    home.turns_on(&[&source, &quiet]).await;
    let item = home.add(&home.bea, "a.epub", &plain("")).await;
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    let none = home
        .says(&home.bea, &item, json!({ "question": text(&item["question"], "id") }))
        .await;
    assert_eq!(
        (none.status, &none.body["question"]),
        (200, &Value::Null),
        "{}",
        none.body
    );
    assert_eq!(none.body["lookup"], lookup("unknown", false));

    let nothing = home.searches(&home.bea, &item, json!({ "author": "Ellison" })).await;
    assert_eq!(nothing.status, 422);
    let stranger = home.searches(&home.ada, &item, json!({ "title": "Lantern" })).await;
    assert_eq!(stranger.status, 404);
    let found = home
        .searches(&home.bea, &item, json!({ "title": "Lantern Road" }))
        .await;
    assert_eq!(
        (found.status, &found.body["silent"]),
        (200, &json!(["The quiet"])),
        "{}",
        found.body
    );
    assert_eq!(found.body["candidates"].as_array().unwrap().len(), 2);
    let found = home
        .searches(&home.bea, &item, json!({ "isbn": "0-306-40615-2" }))
        .await;
    let offer = json!({ "question": found.body["question"], "candidate": found.body["candidates"][0]["id"] });
    assert_eq!(home.now(&home.bea, &item).await["question"], Value::Null);
    let taken = home.says(&home.bea, &item, offer).await;
    assert_eq!(taken.body["lookup"]["identity"], "certain", "{}", taken.body);
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "series")["value"], "The River Gate");
}

#[tokio::test]
async fn a_source_that_is_down_or_goes_away_leaves_a_whole_book() {
    let home = Home::new().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    source.down.store(true, Ordering::Relaxed);
    home.turns_on(&[&source]).await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(
        (&item["state"], &item["lookup"]),
        (&json!("added"), &lookup("unknown", false))
    );

    source.down.store(false, Ordering::Relaxed);
    let path = format!("{PATH}/{}/lookup", text(&item, "id"));
    home.ask(&home.bea, "POST", &path, Value::Null).await;
    home.looks().await;
    let known = home.details(&home.bea, &item).await;
    assert_eq!(field(&known, "description")["value"], "A lamp goes out.");
    home.turns_on(&[]).await;
    let left = home.details(&home.bea, &item).await;
    let names: Vec<&str> = left["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| text(one, "field"))
        .collect();
    assert_eq!(names, ["title", "authors", "language"]);
}

#[tokio::test]
async fn what_was_found_about_a_private_book_stays_with_its_owner_and_goes_with_it() {
    let home = with_two_shared().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.turns_on(&[&source]).await;
    let before = home.rows();
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    assert_ne!(home.rows(), before);
    home.hides(&home.ada, &item).await;
    home.hides(&home.carl, &item).await;
    let gone = home
        .ask(
            &home.bea,
            "DELETE",
            &format!("{PATH}/{}", text(&item, "id")),
            Value::Null,
        )
        .await;
    assert_eq!(gone.status, 204);
    home.looks().await;
    assert_eq!(home.rows(), before);
}

#[tokio::test]
async fn an_undone_place_is_not_made_again_by_looking_the_book_up_again() {
    let home = with_two_shared().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.turns_on(&[&source]).await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["fitted"]["undo"], true, "{item}");
    let path = |end: &str| format!("{PATH}/{}/{end}", text(&item, "id"));
    let undone = home.ask(&home.bea, "POST", &path("undo"), Value::Null).await;
    assert_eq!(
        (undone.status, &undone.body["fitted"]),
        (200, &Value::Null),
        "{}",
        undone.body
    );
    source.asked();
    home.ask(&home.bea, "POST", &path("lookup"), Value::Null).await;
    home.looks().await;
    assert_eq!(source.asked().len(), 1);
    let item = home.now(&home.bea, &item).await;
    assert_eq!((&item["fitted"], &item["question"]), (&Value::Null, &Value::Null));
    assert_eq!(item["lookup"], lookup("certain", false));
}

#[tokio::test]
async fn only_someone_who_may_edit_a_shared_book_is_asked_about_it_and_may_look_it_up() {
    let home = Home::new().await;
    let other = record("s2", "The Lantern Road", "Mara Ellison");
    let source = shelf("shelf", &["shelf"], true, vec![road("s1"), other]);
    home.turns_on(&[&source]).await;
    let item = home.add(&home.ada, "a.epub", &plain("")).await;
    home.looks().await;
    let asked = home.now(&home.ada, &item).await["question"].clone();
    assert_eq!(asked["about"], "record");
    let seen = home
        .ask(&home.carl, "GET", &format!("{PATH}/{}", text(&item, "id")), Value::Null)
        .await;
    assert_eq!(seen.body["question"], Value::Null, "{}", seen.body);
    let answer = json!({ "question": asked["id"], "candidate": asked["candidates"][0]["id"] });
    let refused = [
        home.says(&home.carl, &item, answer).await,
        home.searches(&home.carl, &item, json!({ "title": "Lantern" })).await,
        home.ask(
            &home.carl,
            "POST",
            &format!("{PATH}/{}/lookup", text(&item, "id")),
            Value::Null,
        )
        .await,
        home.ask(
            &home.carl,
            "DELETE",
            &format!("{PATH}/{}/lookup", text(&item, "id")),
            Value::Null,
        )
        .await,
    ];
    for reply in refused {
        assert!(matches!(reply.status, 403 | 404), "{} {}", reply.status, reply.body);
    }
    assert_eq!(home.now(&home.ada, &item).await["question"], asked);
}

#[tokio::test]
async fn the_order_of_the_sources_decides_whose_words_are_shown_and_a_new_order_asks_nobody() {
    let home = Home::new().await;
    let mut said = road("t1");
    said.description.as_mut().unwrap().text = "A road in the dark.".to_owned();
    let first = shelf("first", &["isbn"], false, vec![road("s1")]);
    let second = shelf("second", &["isbn"], false, vec![said]);
    home.turns_on(&[&first, &second]).await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    let before = home.details(&home.bea, &item).await;
    assert_eq!(field(&before, "description")["value"], "A lamp goes out.");
    let order = ["second", "first"].map(str::to_owned);
    wordperch_sources::Sources::set_order(&home.house.db, wordperch_sources_api::Subject::Books, &order).unwrap();
    home.house.server.adding.sources_changed();
    first.asked();
    second.asked();
    home.looks().await;
    let after = home.details(&home.bea, &item).await;
    assert_eq!(field(&after, "description")["value"], "A road in the dark.");
    assert_eq!(field(&after, "description")["source"]["name"], "The second");
    assert_eq!((first.asked(), second.asked()), (Vec::new(), Vec::new()));
}

impl Home {
    fn keeps_from_ai(&self, who: &str, book: &str, private: bool) {
        self.house
            .db
            .execute(
                "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,?)
                 ON CONFLICT DO UPDATE SET private=excluded.private",
                rusqlite::params![self.id(who), book, private],
            )
            .unwrap();
    }
}

#[tokio::test]
async fn no_request_leaves_for_a_book_that_any_reader_keeps_private_from_ai() {
    let home = Home::new().await;
    let source = shelf("shelf", &["isbn"], true, vec![road("s1")]);
    home.permit("bea", true, true, None);
    let mine = home.add(&home.bea, "a.epub", &with_isbn()).await;
    let shared = home
        .add(&home.bea, "b.epub", &volume("The Salt Hours", "Ines Vale", None, ""))
        .await;
    assert_eq!(home.show(&home.bea, &shared, "everyone").await.status, 200);
    home.keeps_from_ai("bea", text(&mine["book"], "id"), true);
    home.keeps_from_ai("carl", text(&shared["book"], "id"), true);

    home.turns_on(&[&source]).await;
    home.looks().await;
    for item in [&mine, &shared] {
        assert_eq!(home.now(&home.bea, item).await["lookup"], Value::Null);
        let path = format!("{PATH}/{}/lookup", text(item, "id"));
        let again = home.ask(&home.bea, "POST", &path, Value::Null).await;
        assert_eq!(again.status, 200, "{}", again.body);
        home.looks().await;
        for body in [json!({ "title": "The Lantern Road" }), json!({ "isbn": ISBN })] {
            let found = home.searches(&home.bea, item, body).await;
            assert_eq!(
                (found.status, &found.body["candidates"], &found.body["silent"]),
                (200, &json!([]), &json!(["The shelf"]))
            );
        }
    }
    assert_eq!(source.asked(), Vec::new());

    home.keeps_from_ai("bea", text(&mine["book"], "id"), false);
    home.looks().await;
    assert_eq!(source.asked().len(), 1);
    assert_eq!(home.now(&home.bea, &mine).await["lookup"], lookup("certain", false));
}
