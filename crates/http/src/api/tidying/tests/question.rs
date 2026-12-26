use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_store::uuid;

use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, ORIGIN, cookie_of, first_text};
use super::super::super::chapter_question::{route, serve};
use super::{HOUR, Session, answer, note};

const ON: &str = r#"{"askAboutChapters":true}"#;
const OFF: &str = r#"{"askAboutChapters":false}"#;

fn question() -> Value {
    json!({
        "text": "Does Mara mean to reach the ferry?",
        "choices": [
            {"text": "Yes, she does", "after": "you believed Mara would cross"},
            {"text": "No, she only walks", "after": "you thought Mara only walked"},
        ],
        "quote": "Mara walked past the stones while the lantern swung.",
    })
}

fn asking() -> Value {
    let mut answer = answer();
    answer["chapter_question"] = question();
    answer
}

impl Session {
    fn asked_about_chapters() -> Self {
        let session = Self::new();
        session.chooses(ON);
        session
    }

    async fn called(&self, who: &str, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
        let local = format!("books/{BOOK}/question{path}");
        let request = Request::builder()
            .method(method.clone())
            .uri(format!("/api/v2/{local}"))
            .header(header::COOKIE, format!("wordperch-reader={}", cookie_of(who)))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let reply = Box::pin(serve(&self.world.api, request, route(&method, &local).unwrap()))
            .await
            .unwrap();
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn question(&self, who: &str) -> Value {
        let (status, body) = self.called(who, Method::GET, "", None).await;
        assert_eq!(status, 200, "{body}");
        body
    }

    async fn posted(&self, who: &str, path: &str, body: Value) -> u16 {
        self.called(who, Method::POST, path, Some(body)).await.0
    }

    async fn shows(&self, id: &str) {
        let shown = json!({"operationId": uuid().unwrap()});
        assert_eq!(self.posted(ANN, &format!("/{id}/shown"), shown).await, 204);
    }

    fn last_request(&self) -> String {
        self.world.script.asked.lock().unwrap().last().unwrap().whole.clone()
    }

    fn reads_on(&self) {
        let whole = i32::try_from(first_text()[1].1.len()).unwrap();
        self.world.read(ANN, "e1", "two", whole);
        self.world.read(ANN, "e1", "three", 900);
        self.stopped(ANN, "e1", -2 * HOUR);
        self.highlight("n3", "three", "Mara lost the lantern", "Oh no.");
    }

    fn chooses(&self, settings: &str) {
        self.world
            .db
            .execute(
                "INSERT INTO ai_preference VALUES(?1,1,?2)
                 ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings",
                params![ANN, settings],
            )
            .unwrap();
    }

    fn setting(&self) -> String {
        self.world
            .db
            .query_row("SELECT settings FROM ai_preference WHERE principal_id=?", [ANN], |r| {
                r.get(0)
            })
            .unwrap()
    }
}

#[tokio::test]
async fn a_question_is_written_with_the_notes_and_answered_from_the_app() {
    let session = Session::asked_about_chapters();
    assert_eq!(session.question(ANN).await, json!({}));
    session.will(vec![Step::Fill(asking())]);
    session.passes(0).await;
    assert_eq!(session.sent(), 1, "it has no request of its own");
    let found = session.question(ANN).await;
    let ask = &found["ask"];
    let id = ask["id"].as_str().unwrap().to_owned();
    assert_eq!(found["back"], Value::Null);
    assert_eq!(ask["chapter"], 1);
    assert_eq!(ask["text"], "Does Mara mean to reach the ferry?");
    assert_eq!(ask["choices"], json!(["Yes, she does", "No, she only walks"]));
    assert_eq!(session.question(BOB).await, json!({}), "it is Ann's alone");
    let path = format!("/{id}");
    assert_eq!(session.posted(BOB, &path, json!({"choice": 0})).await, 404);
    assert_eq!(session.posted(ANN, "/not-a-question", json!({"choice": 0})).await, 404);
    assert_eq!(
        session
            .posted(ANN, &format!("/{}", uuid().unwrap()), json!({"choice": 0}))
            .await,
        404
    );
    for wrong in [json!({"choice": 2}), json!({"choice": -1}), json!({"chosen": 0})] {
        let status = session.posted(ANN, &path, wrong.clone()).await;
        assert!((400..500).contains(&status), "{wrong} gave {status}");
    }
    let status = session
        .posted(ANN, &format!("{path}/shown"), json!({"operationId": "x"}))
        .await;
    assert!((400..500).contains(&status), "{status}");
    session.shows(&id).await;
    assert_eq!(session.question(ANN).await, json!({}));
    for choice in [json!(1), Value::Null, json!(0)] {
        assert_eq!(session.posted(ANN, &path, json!({"choice": choice})).await, 204);
    }
}

#[tokio::test]
async fn a_later_chapter_brings_the_answer_back_once() {
    let session = Session::asked_about_chapters();
    session.will(vec![Step::Fill(asking())]);
    session.passes(0).await;
    let id = session.question(ANN).await["ask"]["id"].as_str().unwrap().to_owned();
    session.shows(&id).await;
    assert_eq!(session.posted(ANN, &format!("/{id}"), json!({"choice": 0})).await, 204);

    session.reads_on();
    let mut later = answer();
    later["notes"] = json!([note("The lantern", "idea", "You felt for Mara.", "s1", &[])]);
    later["settled"] = json!([{"question": "w1", "text": "Corvane has the lantern now.",
        "quote": "Mara lost the lantern to Corvane."}]);
    session.will(vec![Step::Fill(later)]);
    session.passes(3 * HOUR).await;
    assert!(
        session
            .last_request()
            .contains("w1 (chapter 1) Does Mara mean to reach the ferry?")
    );
    let found = session.question(ANN).await;
    assert_eq!(found["ask"], Value::Null);
    let back = &found["back"];
    assert_eq!((back["id"].as_str(), &back["chapter"]), (Some(id.as_str()), &json!(1)));
    assert_eq!(back["thought"], "you believed Mara would cross");
    assert_eq!(back["text"], "Corvane has the lantern now.");
    assert_eq!(
        (&back["quote"]["chapter"], &back["quote"]["href"]),
        (&json!(3), &json!("three"))
    );
    assert_eq!(back["quote"]["quote"], "Mara lost the lantern to Corvane.");
    session.shows(&id).await;
    assert_eq!(session.question(ANN).await, json!({}));
}

#[tokio::test]
async fn a_reader_who_never_chose_is_asked() {
    for settings in [None, Some("{}")] {
        let session = Session::new();
        if let Some(settings) = settings {
            session.chooses(settings);
        }
        session.will(vec![Step::Fill(asking())]);
        session.passes(0).await;
        assert!(
            session.last_request().contains("- chapter_question: "),
            "nothing asked with {settings:?}"
        );
        assert!(
            session.question(ANN).await["ask"].is_object(),
            "nothing offered with {settings:?}"
        );
    }
}

#[tokio::test]
async fn a_reader_who_said_no_is_neither_asked_nor_shown_one() {
    for settings in [OFF, r#"{"askAboutChapters":false,"keepNotes":true}"#] {
        let session = Session::new();
        session.chooses(settings);
        session.will(vec![Step::Fill(answer())]);
        session.passes(0).await;
        let request = session.last_request();
        for word in [
            "chapter_question",
            "settled",
            "one quiet question",
            "What they thought about",
        ] {
            assert!(!request.contains(word), "{word} with {settings}");
        }
        assert_eq!(session.titles().len(), 3, "the notes are written all the same");
        session.chooses(ON);
        assert_eq!(session.question(ANN).await, json!({}), "nothing was kept");
    }
}

#[tokio::test]
async fn three_in_a_row_without_an_answer_turn_the_questions_off_until_the_reader_turns_them_on() {
    let session = Session::asked_about_chapters();
    for (at, book) in ["a", "b", "c"].into_iter().enumerate() {
        session
            .world
            .db
            .execute(
                "INSERT INTO notebook_question(id, principal_id, book_id, chapter, text, choices, source, place,
                    created_at, shown_at, shown_by) VALUES(?1, ?2, ?1, 1, 'Well?', '[]', '{}', '{}', ?3, ?3, 'x')",
                params![book, ANN, i64::try_from(at).unwrap()],
            )
            .unwrap();
    }
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    assert!(!session.last_request().contains("- chapter_question: "));
    assert_eq!(session.setting(), OFF);
    session.chooses(ON);
    session.reads_on();
    let mut asking = asking();
    asking["chapter_question"]["quote"] = "Gate 4: today Jory Vale rang the ferry bell 4 times.".into();
    session.will(vec![Step::Fill(asking)]);
    session.passes(3 * HOUR).await;
    assert_eq!(session.sent(), 2);
    assert!(session.last_request().contains("- chapter_question: "));
    assert_eq!(session.setting(), ON, "the count began anew");
    assert_eq!(session.question(ANN).await["ask"]["chapter"], 2);
}

#[tokio::test]
async fn a_question_left_out_or_unreadable_never_costs_the_notes() {
    for given in [None, Some(Value::Null), Some(json!("Well?")), Some(json!([1]))] {
        let session = Session::asked_about_chapters();
        let mut written = answer();
        if let Some(given) = &given {
            written["chapter_question"] = given.clone();
        }
        session.will(vec![Step::Fill(written)]);
        session.passes(0).await;
        assert!(
            session.last_request().contains("- chapter_question: "),
            "it was asked for"
        );
        assert_eq!(
            session.titles(),
            ["Mara", "The ferry bell", "The story so far"],
            "{given:?}"
        );
        assert_eq!(session.question(ANN).await, json!({}), "{given:?}");
    }
}

#[tokio::test]
async fn a_comeback_left_out_or_unreadable_never_costs_the_notes() {
    for given in [None, Some(Value::Null), Some(json!("w1")), Some(json!([7]))] {
        let session = Session::asked_about_chapters();
        session.will(vec![Step::Fill(asking())]);
        session.passes(0).await;
        let id = session.question(ANN).await["ask"]["id"].as_str().unwrap().to_owned();
        session.shows(&id).await;
        assert_eq!(session.posted(ANN, &format!("/{id}"), json!({"choice": 0})).await, 204);
        session.reads_on();
        let mut written = answer();
        written["notes"] = json!([note("The lantern", "idea", "You felt for Mara.", "s1", &[])]);
        if let Some(given) = &given {
            written["settled"] = given.clone();
        }
        session.will(vec![Step::Fill(written)]);
        session.passes(3 * HOUR).await;
        assert!(session.last_request().contains("w1 (chapter 1)"), "it was asked for");
        assert!(session.titles().contains(&"The lantern".to_owned()), "{given:?}");
        assert_eq!(session.question(ANN).await, json!({}), "{given:?}");
    }
}

#[tokio::test]
async fn a_good_question_does_not_save_bad_notes() {
    for bad in [None, Some(Value::Null), Some(json!("Mara walks."))] {
        let session = Session::asked_about_chapters();
        let mut written = asking();
        match &bad {
            Some(bad) => written["notes"] = bad.clone(),
            None => drop(written.as_object_mut().unwrap().remove("notes")),
        }
        session.will(vec![Step::Fill(written)]);
        session.passes(0).await;
        assert_eq!(session.titles(), Vec::<String>::new(), "{bad:?}");
        assert_eq!(session.question(ANN).await, json!({}), "{bad:?}");
    }
}
