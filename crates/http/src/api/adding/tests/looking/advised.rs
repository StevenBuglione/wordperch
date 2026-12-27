use wordperch_store::now;

use super::super::super::super::ai::space::tests::script::{Script, Step};
use super::super::super::super::ai::space::tests::world::scripted;
use super::super::super::looking::advice;
use super::*;

const NEW: &str = "me/ai/tasks";

struct Advised {
    home: Home,
    script: Arc<Script>,
}

impl Advised {
    async fn new() -> Self {
        Self::of(Home::new().await)
    }

    fn of(mut home: Home) -> Self {
        let script = Arc::<Script>::default();
        let mut server = api(&home.house.server.config.state, true, None);
        server.config.origins.push(ORIGIN.to_owned());
        server.config.intelligence.ai_providers = true;
        server.config.ai.providers.claude = true;
        home.house.server = scripted(server, &script);
        Self { home, script }
    }

    fn will(&self, answer: Value) {
        self.script.steps.lock().unwrap().push_back(Step::Fill(answer));
    }

    fn sent(&self) -> Vec<String> {
        let asked = self.script.asked.lock().unwrap();
        asked.iter().map(|one| one.whole.clone()).collect()
    }

    async fn thinks(&self) {
        advice::round(&self.home.house.server, now()).await.unwrap();
        self.home.looks().await;
    }

    async fn unknown(&self, file: &[u8]) -> Value {
        let item = self.home.add(&self.home.bea, "a.epub", file).await;
        self.home.looks().await;
        let item = self.home.now(&self.home.bea, &item).await;
        assert_eq!(item["lookup"], lookup("unknown", false), "{item}");
        item
    }
}

fn names(kind: &str, value: &str) -> Value {
    json!({ "kind": kind, "value": value })
}

fn fields(details: &Value) -> Vec<(&str, &Value)> {
    let fields = details["fields"].as_array().unwrap();
    fields.iter().map(|one| (text(one, "field"), &one["value"])).collect()
}

#[tokio::test]
async fn an_ai_only_names_a_number_and_every_field_comes_from_the_record_fetched_for_it() {
    let advised = Advised::new().await;
    let home = &advised.home;
    let source = shelf("shelf", &["isbn"], false, vec![road("s1")]);
    home.turns_on(&[&source]).await;
    let item = advised.unknown(&plain("")).await;
    source.asked();
    advised.will(names("isbn", "0-306-40615-2"));
    advised.thinks().await;

    let asked = Question::ReadBook(wordperch_sources_api::records::Identifier {
        kind: "isbn".to_owned(),
        value: ISBN.to_owned(),
    });
    assert_eq!(source.asked(), [asked]);
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["lookup"], lookup("certain", false), "{item}");
    let details = home.details(&home.bea, &item).await;
    let found = field(&details, "description");
    assert_eq!(
        (&found["value"], &found["source"]["id"]),
        (&json!("A lamp goes out."), &json!("shelf"))
    );
    let sent = advised.sent();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("The Lantern Road"), "{sent:?}");
    advised.thinks().await;
    assert_eq!(advised.sent().len(), 1, "one book is asked about once");
}

#[tokio::test]
async fn nothing_an_ai_says_without_a_fetched_record_behind_it_reaches_the_book() {
    let invented = json!({ "kind": "isbn", "value": ISBN, "title": "The Glass Coast", "authors": ["Nora Quill"] });
    let other = {
        let mut other = record("s2", "Cooking for Two", "Otto Brandt");
        other.identifiers = road("s1").identifiers;
        other
    };
    let answers = [
        (names("isbn", ISBN), Vec::new()),
        (names("isbn", ISBN), vec![other]),
        (names("isbn", "9780306406158"), vec![road("s1")]),
        (names("shelfmark", "s1"), vec![road("s1")]),
        (names("", ""), vec![road("s1")]),
        (invented, vec![road("s1")]),
    ];
    for (answer, records) in answers {
        let advised = Advised::new().await;
        let home = &advised.home;
        home.turns_on(&[&shelf("shelf", &["isbn"], false, records)]).await;
        let item = advised.unknown(&plain("")).await;
        let before = home.details(&home.bea, &item).await;
        advised.will(answer.clone());
        advised.thinks().await;
        assert_eq!(advised.sent().len(), 1, "{answer}");
        let after = home.details(&home.bea, &item).await;
        assert_eq!(fields(&after), fields(&before), "{answer}");
        let item = home.now(&home.bea, &item).await;
        assert_eq!(
            (&item["lookup"], &item["question"]),
            (&lookup("unknown", false), &Value::Null),
            "{answer}"
        );
    }
}

#[tokio::test]
async fn a_record_an_ai_led_to_that_only_partly_fits_is_asked_about() {
    let advised = Advised::new().await;
    let home = &advised.home;
    home.turns_on(&[&shelf("shelf", &["isbn"], false, vec![road("s1")])])
        .await;
    let item = advised
        .unknown(&volume("The Lamp Road", "Mara Ellison", None, ""))
        .await;
    advised.will(names("isbn", ISBN));
    advised.thinks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["question"]["about"], "record", "{item}");
    assert_eq!(item["question"]["candidates"][0]["name"], "The Lantern Road");
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "title")["value"], "The Lamp Road");
    let none = json!({ "question": text(&item["question"], "id") });
    assert_eq!(home.says(&home.bea, &item, none).await.status, 200);
    advised.thinks().await;
    assert_eq!(advised.sent().len(), 1, "what the reader answered is not asked again");
}

fn long_there(home: &Home) {
    home.house
        .db
        .execute("UPDATE folder_entry SET added_at=added_at-8*86400", [])
        .unwrap();
}

async fn between_two_authors() -> (Advised, Value) {
    let home = Home::new().await;
    for (file, title, author) in [
        ("one.epub", "The Salt Door", "Mara Ellison"),
        ("two.epub", "Cold Harbour", "Martin Ellison"),
    ] {
        home.add(&home.ada, file, &volume(title, author, None, "")).await;
    }
    long_there(&home);
    let advised = Advised::of(home);
    let home = &advised.home;
    let mut told = road("s1");
    told.series.clear();
    home.turns_on(&[&shelf("shelf", &["isbn"], false, vec![told])]).await;
    let isbn = format!("<dc:identifier>urn:isbn:{ISBN}</dc:identifier>");
    let file = volume("The Lantern Road", "M. Ellison", None, &isbn);
    let item = home.add(&home.bea, "a.epub", &file).await;
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["question"]["about"], "author", "{item}");
    assert_eq!(item["question"]["candidates"].as_array().unwrap().len(), 2);
    (advised, item)
}

fn at(item: &Value, name: &str) -> usize {
    let candidates = item["question"]["candidates"].as_array().unwrap();
    1 + candidates.iter().position(|one| one["name"] == name).unwrap()
}

#[tokio::test]
async fn an_ai_chooses_among_the_offered_authors_and_its_choice_can_be_undone() {
    let (advised, item) = between_two_authors().await;
    let home = &advised.home;
    advised.will(json!({ "match": at(&item, "Mara Ellison") }));
    advised.thinks().await;
    let placed = home.now(&home.bea, &item).await;
    assert_eq!(placed["question"], Value::Null, "{placed}");
    assert_eq!(placed["fitted"]["undo"], true, "{placed}");
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "authors")["value"], json!(["Mara Ellison"]));
    let sent = advised.sent();
    assert_eq!(sent.len(), 1);
    assert!(!sent[0].contains("The Salt Door") && !sent[0].contains("Cold Harbour"));

    let path = format!("{PATH}/{}/undo", text(&item, "id"));
    let back = home.ask(&home.bea, "POST", &path, Value::Null).await;
    assert_eq!(back.status, 200, "{}", back.body);
    advised.thinks().await;
    let details = home.details(&home.bea, &item).await;
    assert_eq!(field(&details, "authors")["value"], json!(["M. Ellison"]));
    assert_eq!(advised.sent().len(), 1);
}

#[tokio::test]
async fn an_invented_author_or_series_is_refused_and_the_question_stays_with_the_reader() {
    let (_, seen) = between_two_authors().await;
    let answers = [
        json!({ "match": 3 }),
        json!({ "match": -1 }),
        json!({ "match": "Nora Quill" }),
        json!({ "match": at(&seen, "Mara Ellison"), "name": "Nora Quill" }),
        json!({ "series": "The Glass Coast" }),
        json!({ "match": 0 }),
        json!({ "match": at(&seen, "Martin Ellison") }),
    ];
    for answer in answers {
        let (advised, item) = between_two_authors().await;
        let home = &advised.home;
        let before = home.details(&home.bea, &item).await;
        advised.will(answer.clone());
        advised.thinks().await;
        assert_eq!(advised.sent().len(), 1, "{answer}");
        let after = home.now(&home.bea, &item).await;
        assert_eq!(
            (&after["question"], &after["fitted"]),
            (&item["question"], &Value::Null),
            "{answer}"
        );
        assert_eq!(home.details(&home.bea, &item).await, before, "{answer}");
    }
}

#[tokio::test]
async fn an_ai_joins_a_book_to_a_series_the_library_has() {
    let home = with_two_shared().await;
    long_there(&home);
    let advised = Advised::of(home);
    let home = &advised.home;
    home.turns_on(&[&shelf("shelf", &["isbn"], false, vec![road("s1")])])
        .await;
    let isbn = format!("<dc:identifier>urn:isbn:{ISBN}</dc:identifier>");
    let file = volume("The Lantern Road", "M. Ellison", None, &isbn);
    let item = home.add(&home.bea, "a.epub", &file).await;
    home.looks().await;
    let item = home.now(&home.bea, &item).await;
    assert_eq!(item["question"]["about"], "series", "{item}");
    advised.will(json!({ "match": 1 }));
    advised.thinks().await;
    let item = home.now(&home.bea, &item).await;
    let joined = &item["fitted"]["changes"][0];
    assert_eq!(
        (&joined["series"]["name"], &joined["number"]),
        (&json!("The River Gate"), &json!(4.0)),
        "{item}"
    );
}

#[tokio::test]
async fn no_ai_is_asked_about_a_kept_back_book_an_old_one_or_past_the_daily_limit() {
    let advised = Advised::new().await;
    let home = &advised.home;
    home.turns_on(&[&shelf("shelf", &["isbn"], false, Vec::new())]).await;
    let item = advised.unknown(&plain("")).await;
    let book = text(&item["book"], "id").to_owned();
    let change = |sql: &str, args: &[&dyn rusqlite::ToSql]| {
        assert_ne!(home.house.db.execute(sql, args).unwrap(), 0, "{sql}");
    };
    let bea = home.id("bea");
    change(
        "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)",
        &[&bea, &book],
    );
    advised.thinks().await;
    change("DELETE FROM ai_book_policy", &[]);
    change("UPDATE folder_entry SET added_at=added_at-8*86400", &[]);
    advised.thinks().await;
    change("UPDATE folder_entry SET added_at=added_at+8*86400", &[]);
    for spent in 0..wordperch_intelligence_api::usage::PLACES_A_DAY {
        change(
            "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
             VALUES(?2,'spent-'||?1,?3,'place_book','m','local','completed',?4)",
            &[&spent, &bea, &book, &now()],
        );
    }
    advised.thinks().await;
    assert_eq!(advised.sent(), Vec::<String>::new());
    change("DELETE FROM ai_operation", &[]);
    advised.will(names("", ""));
    advised.thinks().await;
    assert_eq!(advised.sent().len(), 1);
    let tasks = home.get(&home.bea, NEW).await.to_string();
    assert!(tasks.contains("Finding out which book"), "{tasks}");
}
