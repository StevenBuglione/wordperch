use axum::http::Method;
use serde_json::{Value, json};

use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK};
use super::{HOUR, Session, again, answer, desk, ended, newest, with_tidying};

const TAPS: [&str; 9] = [
    "00000000-0000-4000-8000-000000000000",
    "00000000-0000-4000-8000-000000000001",
    "00000000-0000-4000-8000-000000000002",
    "00000000-0000-4000-8000-000000000003",
    "00000000-0000-4000-8000-000000000004",
    "00000000-0000-4000-8000-000000000005",
    "00000000-0000-4000-8000-000000000006",
    "00000000-0000-4000-8000-000000000007",
    "00000000-0000-4000-8000-000000000008",
];

fn said(text: &str, from: &str) -> Value {
    json!({"text": text, "from": [from]})
}

fn one_page() -> Value {
    json!({
        "about": "fiction",
        "made": [said("She walks alone.", "s1")],
        "things": [{"name": "Mara", "kind": "person",
            "moments": [{"text": "Mara walks past the stones.", "from": ["s1"], "ends": false}]}],
        "ties": [], "wondered": [], "changed": [], "meets": [],
    })
}

impl Session {
    fn finished(&self, ago: i64) {
        self.world
            .db
            .execute(
                "INSERT INTO reader_finish_event(principal_id,book_id,at,source) VALUES(?,?,?,'mark')",
                rusqlite::params![ANN, BOOK, self.at - ago],
            )
            .unwrap();
    }

    fn whole_pages(&self) -> i64 {
        self.world
            .count("SELECT count(*) FROM notebook_page WHERE kind='book' AND deleted_at IS NULL")
    }

    async fn ask(&self, who: &str, id: &str) -> (u16, Value) {
        let path = format!("me/notebook/books/{BOOK}/one-page");
        let body = json!({"operationId": id});
        desk::send(&self.world, who, Method::POST, &path, Some(&body)).await
    }

    async fn offers(&self) -> bool {
        let journal: Value = desk::get(&self.world, ANN, &format!("me/notebook/books/{BOOK}")).await;
        journal["canMakeOnePage"] == true
    }
}

#[tokio::test]
async fn a_finished_book_is_put_on_one_page_once_after_its_notes_are_tidied() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    session.finished(HOUR);
    session.will(vec![Step::Fill(one_page())]);
    session.passes(60).await;
    let shown = newest(&session).await;
    assert_eq!((session.sent(), session.whole_pages()), (2, 1), "{shown}");
    let asked = session.world.script.asked.lock().unwrap()[1].clone();
    assert_eq!(asked.names, Vec::<String>::new(), "it is offered no tools");
    assert!(asked.whole.contains("She walks alone."), "notes already filed are used");
    assert!(
        asked.whole.contains("Mara walks alone past the stones."),
        "so are the tidied notes"
    );
    let shown = newest(&session).await;
    assert!(shown["title"].as_str().unwrap().starts_with("One page for"), "{shown}");
    for minutes in [1, 60, 24 * 60] {
        session.passes(minutes * 60).await;
    }
    assert_eq!(session.sent(), 2, "it isn't made again by itself");
}

#[tokio::test]
async fn an_unfinished_or_private_book_is_left_alone() {
    let session = with_tidying();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!((session.sent(), session.whole_pages()), (1, 0));
    assert!(!session.offers().await);
    let (status, refused) = session.ask(ANN, TAPS[6]).await;
    assert_eq!((status, &refused["code"]), (409, &json!("notebook_book_not_finished")));
    session.finished(60);
    assert!(session.offers().await);
    let hide =
        format!("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1)");
    session.world.db.execute_batch(&hide).unwrap();
    session.passes(60).await;
    assert!(!session.offers().await);
    let (status, refused) = session.ask(ANN, TAPS[7]).await;
    assert!(status >= 400, "{refused}");
    assert_eq!((session.sent(), session.whole_pages()), (1, 0));
}

#[tokio::test]
async fn a_book_finished_long_ago_is_made_when_the_reader_asks_and_two_taps_are_one() {
    let session = with_tidying();
    session.finished(400 * 24 * HOUR);
    session.will(vec![Step::Hang]);
    let (status, task) = session.ask(ANN, TAPS[1]).await;
    assert_eq!((status, &task["id"]), (200, &json!(TAPS[1])), "{task}");
    session.world.script.reached.notified().await;
    assert_eq!(session.ask(ANN, TAPS[1]).await.1["id"], TAPS[1]);
    assert_eq!(session.ask(ANN, TAPS[2]).await.1["id"], TAPS[1], "one is under way");
    let (status, _) = session
        .world
        .send(ANN, Method::POST, &format!("me/ai/tasks/{}/cancel", TAPS[1]), None)
        .await;
    assert_eq!((status, session.whole_pages()), (200, 0));
    ended(&session, TAPS[1]).await;
    session.will(vec![Step::Fill(one_page())]);
    session.ask(ANN, TAPS[4]).await;
    let done = ended(&session, TAPS[4]).await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!((session.sent(), session.whole_pages()), (2, 1));
    assert!(session.ask(BOB, TAPS[3]).await.0 >= 400, "it is the reader's own");
}

#[tokio::test]
async fn an_unusable_answer_adds_nothing_and_can_be_tried_again() {
    let session = with_tidying();
    session.finished(400 * 24 * HOUR);
    let mut unsourced = one_page();
    unsourced["made"][0]["from"] = json!([]);
    session.will(vec![Step::Fill(unsourced)]);
    session.ask(ANN, TAPS[5]).await;
    let failed = ended(&session, TAPS[5]).await;
    assert_eq!((&failed["status"], session.whole_pages()), (&json!("failed"), 0));
    assert_eq!(failed["retryable"], true, "{failed}");
    session.world.script.steps.lock().unwrap().clear();
    session.will(vec![Step::Fill(one_page())]);
    let (status, trying) = again(&session, ANN, TAPS[5]).await;
    assert_eq!(status, 200, "{trying}");
    let done = ended(&session, trying["id"].as_str().unwrap()).await;
    assert_eq!((&done["status"], session.whole_pages()), (&json!("done"), 1), "{done}");
}

#[tokio::test]
async fn a_server_that_does_not_write_pages_says_so() {
    let session = Session::new();
    session.finished(60);
    assert!(!session.offers().await);
    let (status, refused) = session.ask(ANN, TAPS[8]).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("notebook_pages_not_written_here"))
    );
}

#[tokio::test]
async fn a_finished_page_is_left_unmade_when_notes_are_turned_off_or_the_day_is_used_up() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    session.finished(HOUR);
    let keeps = |on: bool| {
        session
            .world
            .db
            .execute(
                "INSERT OR REPLACE INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?)",
                rusqlite::params![ANN, json!({"keepNotes": on}).to_string()],
            )
            .unwrap();
    };
    keeps(false);
    session.passes(60).await;
    assert_eq!((session.sent(), session.whole_pages()), (1, 0));
    keeps(true);
    for at in 0..5 {
        session
            .world
            .db
            .execute(
                "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
                 VALUES(?,?,?,'tidy','m','local','completed',?)",
                rusqlite::params![ANN, format!("earlier-{at}"), BOOK, session.at],
            )
            .unwrap();
    }
    session.passes(120).await;
    assert_eq!((session.sent(), session.whole_pages()), (1, 0), "six is the most");
    session.will(vec![Step::Fill(one_page())]);
    session.passes(24 * HOUR + 120).await;
    assert_eq!(
        (session.sent(), session.whole_pages()),
        (2, 1),
        "it is made the next day"
    );
}
