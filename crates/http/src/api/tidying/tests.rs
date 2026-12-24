use std::time::Duration;

use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_intelligence_api::usage::Privacy;
use wordperch_jobs_api::Queue as _;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Search};
use wordperch_store::{Error, now};

use super::super::ai::space::tests::script::{Step, say};
use super::super::ai::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World, first_text};
use super::super::ai_settings::receipts::kept_private;
use super::super::jobs;
use super::super::note_pages::tests::desk;
use super::super::reader_data::forgotten;
use super::{KIND, QUIET, round, spawn};
use crate::{Ports, Services, Tested};

mod limits;

const HOUR: i64 = 60 * 60;

struct Session {
    world: World,
    at: i64,
}

impl Session {
    fn new() -> Self {
        Self::on(World::new())
    }

    fn on(world: World) -> Self {
        let session = Self { world, at: now() };
        let whole = i32::try_from(first_text()[0].1.len()).unwrap();
        session.world.read(ANN, "e1", "one", whole);
        session.world.read(ANN, "e1", "two", 900);
        session.stopped(ANN, "e1", HOUR);
        session.highlight("n1", "one", "Mara walked past the stones", "She walks alone.");
        session.highlight("n2", "two", "Jory Vale rang the ferry bell", "");
        session
    }

    fn stopped(&self, reader: &str, edition: &str, ago: i64) {
        self.world
            .db
            .execute(
                "UPDATE reading_checkpoint SET saved_at=? WHERE principal_id=? AND edition_id=?",
                params![self.at - ago, reader, edition],
            )
            .unwrap();
    }

    fn highlight(&self, id: &str, href: &str, quote: &str, body: &str) {
        self.world
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
                 VALUES(?1,?2,?3,'e1',?4,8,?5,?6,?7,1,?8,?8)",
                params![id, ANN, BOOK, href, 8 + i64::try_from(quote.len()).unwrap(), quote, body, self.at - 2 * HOUR],
            )
            .unwrap();
    }

    fn will(&self, steps: Vec<Step>) {
        self.world.script.steps.lock().unwrap().extend(steps);
    }

    async fn passes(&self, seconds: i64) {
        Box::pin(round(&self.world.api, self.at + seconds)).await.unwrap();
    }

    fn sent(&self) -> usize {
        self.world.requests()
    }

    fn titles(&self) -> Vec<String> {
        let pages = Notebook::pages::<Ports<Tested>>(&self.world.db, ANN, &Search::default()).unwrap();
        let mut titles: Vec<String> = pages.pages.into_iter().map(|page| page.title).collect();
        titles.sort();
        titles
    }

    async fn waiting(&self) -> i64 {
        let journal: Value = desk::get(&self.world, ANN, &format!("me/notebook/books/{BOOK}")).await;
        journal["scrapCount"].as_i64().unwrap()
    }

    fn jobs(&self, state: &str) -> i64 {
        self.world.count(&format!(
            "SELECT count(*) FROM server_job WHERE kind='{KIND}' AND state='{state}'"
        ))
    }
}

fn note(title: &str, kind: &str, text: &str, scrap: &str, links: &[&str]) -> Value {
    json!({"page": "", "title": title, "kind": kind, "text": text, "replaces": "", "scraps": [scrap],
        "quote": "", "links": links})
}

fn with_quote(mut note: Value, quote: &str) -> Value {
    note["quote"] = quote.into();
    note
}

fn answer() -> Value {
    json!({
        "about": "fiction",
        "notes": [
            with_quote(
                note("Mara", "person", "Mara walks alone past the stones.", "s1", &[]),
                "Gate 3: today Jory Vale rang",
            ),
            note("The ferry bell", "idea", "Jory Vale rings the bell while Mara walks.", "s2", &["n1"]),
        ],
        "story": {"title": "The story so far", "text": "Mara walks to the ferry, where Jory Vale rings the bell."},
        "ask": {"text": "", "page": ""},
    })
}

#[tokio::test]
async fn notes_are_filed_once_after_reading_stops_and_nothing_is_sent_without_new_scraps() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!(session.titles(), ["Mara", "The ferry bell", "The story so far"]);
    assert_eq!((session.sent(), session.waiting().await), (1, 0));
    let asked = session.world.script.asked.lock().unwrap()[0].clone();
    assert_eq!(asked.names, Vec::<String>::new(), "tidying is offered no tools");
    assert!(
        asked
            .whole
            .contains("[1] (chapter 1) Step 1: Mara walked past the stones"),
        "what was read is sent"
    );
    assert!(asked.whole.contains("Jory Vale rang the ferry bell"));
    assert!(
        !asked.whole.contains("Corvane"),
        "nothing past the reader's place is sent"
    );
    for minutes in [1, 60, 24 * 60] {
        session.passes(minutes * 60).await;
    }
    session.stopped(ANN, "e1", -2 * HOUR);
    session.passes(3 * HOUR).await;
    assert_eq!(session.sent(), 1, "a session without scraps sends nothing");
    let home: Value = desk::get(&session.world, ANN, "me/notebook").await;
    let told = "WordPerch made 2 pages and brought the story up to date.";
    assert_eq!(home["worthKnowing"]["text"], told);
    let change = home["worthKnowing"]["change"].as_str().unwrap();
    let path = format!("me/notebook/changes/{change}/undo");
    let (status, undone) = desk::send(&session.world, ANN, Method::POST, &path, None).await;
    assert_eq!(status, 200, "{undone}");
    assert_eq!(session.titles(), Vec::<String>::new());
    session.stopped(ANN, "e1", -5 * HOUR);
    session.passes(6 * HOUR).await;
    assert_eq!(
        (session.sent(), session.waiting().await),
        (1, 2),
        "undone notes aren't made again"
    );
}

#[tokio::test]
async fn a_finished_tidying_shows_in_activity_under_the_readers_name_only() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    let shown = session.world.get(ANN, "me/ai/tasks").await.to_string();
    assert!(shown.contains("Tidy notes on"), "{shown}");
    assert!(shown.contains("Sent 2 passages to"), "{shown}");
    assert!(
        !session
            .world
            .get(BOB, "me/ai/tasks")
            .await
            .to_string()
            .contains("Tidy notes")
    );
    let title: String = session
        .world
        .db
        .query_row("SELECT title FROM server_job", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "Tidy notes", "the owner's list names no book");
}

#[tokio::test]
async fn nothing_is_sent_while_the_reader_is_reading_anything() {
    let session = Session::new();
    session.stopped(ANN, "e1", QUIET - 60);
    session.passes(0).await;
    session.stopped(ANN, "e1", HOUR);
    session.world.read(ANN, "e2", "one", 90);
    session.stopped(ANN, "e2", 60);
    session.passes(0).await;
    assert_eq!((session.sent(), session.jobs("done")), (0, 0));
    session.will(vec![Step::Fill(answer())]);
    session.passes(QUIET).await;
    assert_eq!(session.sent(), 1);
    assert_eq!(
        session.world.count(&format!(
            "SELECT count(*) FROM notebook_page WHERE book_id='{OTHER_BOOK}'"
        )),
        0
    );
}

#[tokio::test]
async fn a_chat_after_reading_waits_too_and_its_question_is_a_scrap() {
    let session = Session::new();
    session
        .world
        .old_chat(ANN, "chat-1", "Why does the lantern swing?", "The wind.");
    let context = json!([{"kind": "book", "label": "The Lantern", "book": BOOK, "upToChapter": 1}]).to_string();
    session
        .world
        .db
        .execute(
            "UPDATE ai_message SET context=?1, created_at=?2 WHERE id='chat-1-1'",
            params![context, (session.at - 60) * 1_000],
        )
        .unwrap();
    session.passes(0).await;
    assert_eq!(session.sent(), 0, "the reader has only just asked");
    session.will(vec![Step::Fill(answer())]);
    session.passes(QUIET).await;
    let asked = session.world.script.asked.lock().unwrap()[0].whole.clone();
    assert!(
        asked.contains(r#"They asked: \"Why does the lantern swing?\""#),
        "{asked}"
    );
}

#[tokio::test]
async fn a_private_book_and_no_account_send_nothing_and_fail_nowhere() {
    let session = Session::new();
    let set = |sql: &str| session.world.db.execute_batch(sql).unwrap();
    let quiet = |after: i64| {
        let session = &session;
        async move {
            session.passes(after).await;
            assert_eq!(
                (session.sent(), session.jobs("failed"), session.titles().len()),
                (0, 0, 0)
            );
            assert_eq!(session.waiting().await, 2, "the scraps still collect");
        }
    };
    set(&format!(
        "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1)"
    ));
    quiet(0).await;
    set("DELETE FROM ai_book_policy");
    let choose = |model: &str| {
        let settings = json!({"defaultModel": model}).to_string();
        set("DELETE FROM ai_preference");
        session
            .world
            .db
            .execute(
                "INSERT INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?)",
                [ANN, &settings],
            )
            .unwrap();
    };
    choose("source");
    quiet(60).await;
    choose("account:gone");
    session.stopped(ANN, "e1", -120);
    quiet(120 + QUIET).await;
    choose("account:large");
    session.stopped(ANN, "e1", -2 * HOUR);
    session.will(vec![Step::Fill(answer())]);
    session.passes(3 * HOUR).await;
    assert_eq!(session.titles().len(), 3, "it starts once an account is chosen");
}

#[tokio::test]
async fn ai_off_and_a_limit_already_reached_send_nothing_and_fail_nowhere() {
    for (allowed, daily) in [(0, None), (1, Some(1))] {
        let session = Session::new();
        let db = &session.world.db;
        db.execute(
            "INSERT OR REPLACE INTO reader_permission(principal_id,updated_at,intelligence,daily_requests) VALUES(?,1,?,?)",
            params![ANN, allowed, daily],
        )
        .unwrap();
        db.execute(
            "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
             VALUES(?,'earlier',?,'ask','m','local','completed',?)",
            params![ANN, BOOK, session.at - 60],
        )
        .unwrap();
        session.passes(0).await;
        assert_eq!(
            (session.sent(), session.jobs("failed"), session.titles().len()),
            (0, 0, 0)
        );
        assert_eq!(session.waiting().await, 2, "the scraps still collect");
    }
}

fn keep_notes(session: &Session, on: bool) {
    let settings = if on { "{}" } else { r#"{"keepNotes":false}"# };
    session
        .world
        .db
        .execute(
            "INSERT INTO ai_preference VALUES(?1,1,?2)
             ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings",
            params![ANN, settings],
        )
        .unwrap();
}

#[tokio::test]
async fn a_reader_who_keeps_their_own_notes_has_nothing_sent() {
    let session = Session::new();
    keep_notes(&session, false);
    session.passes(0).await;
    assert_eq!(
        (session.sent(), session.jobs("failed"), session.titles().len()),
        (0, 0, 0)
    );
    assert_eq!(session.waiting().await, 2, "the scraps still collect");
    keep_notes(&session, true);
    session.will(vec![Step::Fill(answer())]);
    session.passes(60).await;
    assert_eq!((session.sent(), session.titles().len()), (1, 3), "turned on again");
}

#[tokio::test]
async fn turning_it_off_while_the_model_writes_takes_nothing_from_it() {
    let session = Session::new();
    session.will(vec![Step::OwnNotes, Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!(
        (session.sent(), session.titles().len(), session.jobs("failed")),
        (1, 0, 0)
    );
    assert_eq!(newest(&session).await["status"], "refused");
}

#[tokio::test]
async fn a_book_made_private_while_the_model_writes_takes_nothing_from_it() {
    let session = Session::new();
    session.will(vec![Step::Private(BOOK), Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!(
        (session.sent(), session.titles().len(), session.jobs("failed")),
        (1, 0, 0)
    );
}

#[tokio::test]
async fn nonsense_half_an_answer_and_a_broken_rule_leave_the_notebook_as_it_was() {
    let mut untrue = answer();
    untrue["notes"][0]["quote"] = json!("the lantern went out");
    let mut spoiled = answer();
    spoiled["notes"][1]["text"] = json!("Corvane will take the lantern.");
    let whole = answer().to_string();
    let half: &'static str = whole[..whole.len() / 2].to_owned().leak();
    for step in [
        say(&["I would rather not."]),
        say(&[half]),
        Step::Nothing,
        Step::Fill(json!({"about": "fiction"})),
        Step::Fill(untrue),
        Step::Fill(spoiled),
    ] {
        let session = Session::new();
        let shown = format!("{step:?}");
        session.will(vec![step]);
        session.passes(0).await;
        assert_eq!((session.sent(), session.titles().len()), (1, 0), "{shown}");
        assert_eq!(session.waiting().await, 2);
        session.passes(60).await;
        assert_eq!(session.sent(), 1, "it isn't asked again until the reader has read more");
        session.highlight("n3", "two", "Gate 2", "");
        session.stopped(ANN, "e1", -2 * HOUR);
        session.will(vec![Step::Fill(answer())]);
        session.passes(3 * HOUR).await;
        assert_eq!(
            (session.sent(), session.titles().len()),
            (2, 3),
            "the scraps get another chance"
        );
    }
}

#[tokio::test]
async fn a_tidying_stopped_from_activity_changes_nothing() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    let stopping = async {
        session.world.script.reached.notified().await;
        let tasks = session.world.get(ANN, "me/ai/tasks").await;
        let path = format!("me/ai/tasks/{}/cancel", tasks["running"][0]["id"].as_str().unwrap());
        session.world.send(ANN, Method::POST, &path, None).await
    };
    let ((), (status, body)) = tokio::join!(session.passes(0), stopping);
    assert_eq!(status, 200, "{body}");
    assert_eq!((session.titles().len(), session.jobs("failed")), (0, 0));
}

#[tokio::test(start_paused = true)]
async fn a_model_that_never_answers_is_given_up_on() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    session.passes(0).await;
    assert_eq!(
        (session.sent(), session.titles().len(), session.jobs("done")),
        (1, 0, 1)
    );
    let open = "SELECT count(*) FROM ai_operation WHERE state='started'";
    assert_eq!(session.world.count(open), 0, "its receipt is closed");
    let tasks = session.world.get(ANN, "me/ai/tasks").await;
    assert!(tasks["running"].as_array().is_none_or(Vec::is_empty), "{tasks}");
    assert_eq!(session.waiting().await, 2);
}

#[tokio::test]
async fn a_restart_in_the_middle_does_not_send_or_file_twice() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    tokio::select! {
        () = session.passes(0) => panic!("the model never answers"),
        () = session.world.script.reached.notified() => {}
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(session.jobs("running"), 1);
    let store = session.world.api.store().unwrap();
    let recovered = store.write(|tx| Ok::<_, Error>(<Tested as Services>::Jobs::recover(tx, session.at)?));
    assert_eq!(recovered.unwrap(), 1);
    session.will(vec![Step::Fill(answer())]);
    session.passes(60).await;
    assert_eq!(
        (session.sent(), session.titles().len(), session.jobs("done")),
        (1, 0, 1)
    );
    session.world.script.steps.lock().unwrap().clear();
    session.highlight("n3", "two", "Gate 2", "");
    session.stopped(ANN, "e1", -2 * HOUR);
    session.will(vec![Step::Fill(answer())]);
    session.passes(3 * HOUR).await;
    assert_eq!((session.sent(), session.titles().len()), (2, 3));
}

#[tokio::test]
async fn a_restart_after_filing_files_nothing_more() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    session
        .world
        .db
        .execute("UPDATE server_job SET state='queued', finished_at=NULL", [])
        .unwrap();
    session.passes(60).await;
    assert_eq!(
        (session.sent(), session.titles().len(), session.jobs("done")),
        (1, 3, 1)
    );
}

#[tokio::test(start_paused = true)]
async fn it_is_off_until_the_server_is_told_otherwise() {
    for on in [false, true] {
        let session = Session::on(World::set_up(|server| server.config.intelligence.tidying = on));
        session.will(vec![Step::Fill(answer())]);
        jobs::spawn(&session.world.api);
        spawn(&session.world.api);
        let mut left = 600;
        while left > 0 && session.jobs("done") == 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            left -= 1;
        }
        assert_eq!(
            (session.sent(), session.titles().len()),
            if on { (1, 3) } else { (0, 0) }
        );
    }
}

fn notes_from(session: &Session, title: &str) -> i64 {
    session.world.count(&format!(
        "SELECT count(*) FROM notebook_page WHERE book_id='{BOOK}' AND title='{title}'"
    ))
}

fn gone(tx: &rusqlite::Connection, forgets: bool, at: i64) -> wordperch_store::Result<Vec<(String, i64)>> {
    if forgets {
        return forgotten::<Tested>(tx, ANN, BOOK, at);
    }
    let private = Privacy {
        revision: 0,
        private: true,
    };
    kept_private::<Tested>(tx, ANN, BOOK, &private, at).map(|(_, pages)| pages)
}

#[tokio::test]
async fn a_book_made_private_or_forgotten_takes_its_tidied_notes_along() {
    for forgets in [false, true] {
        let session = Session::new();
        session.will(vec![Step::Fill(answer())]);
        session.passes(0).await;
        assert_eq!(notes_from(&session, "Mara"), 1);
        let at = session.at;
        let store = session.world.api.store().unwrap();
        let changed = store.write(|tx| gone(tx, forgets, at)).unwrap();
        assert_eq!(changed.len(), 3, "open pages are told");
        assert_eq!(session.titles(), Vec::<String>::new());
        assert_eq!(session.world.count("SELECT count(*) FROM notebook_change"), 0);
        assert_eq!(session.world.count("SELECT count(*) FROM notebook_block"), 0);
    }
}

async fn newest(session: &Session) -> Value {
    session.world.get(ANN, "me/ai/tasks").await["recent"][0].clone()
}

async fn again(session: &Session, who: &str, id: &str) -> (u16, Value) {
    let path = format!("me/ai/tasks/{id}/retry");
    session.world.send(who, Method::POST, &path, None).await
}

async fn ended(session: &Session, id: &str) -> Value {
    for _ in 0..500 {
        let task = session.world.get(ANN, &format!("me/ai/tasks/{id}")).await;
        if !["queued", "running"].contains(&task["status"].as_str().unwrap()) {
            return task;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the task never ended");
}

fn with_tidying() -> Session {
    Session::on(World::set_up(|server| server.config.intelligence.tidying = true))
}

#[tokio::test]
async fn a_failed_tidying_says_why_and_can_be_tried_again_once_per_try() {
    let session = with_tidying();
    let mut ahead = answer();
    ahead["story"]["text"] = json!("It ends badly for Corvane.");
    session.will(vec![Step::Fill(ahead)]);
    session.passes(0).await;
    let failed = newest(&session).await;
    assert_eq!((&failed["status"], &failed["kind"]), (&json!("failed"), &json!("tidy")));
    let said = failed["error"]["message"].as_str().unwrap();
    assert!(said.contains("nothing was added to your notebook"), "{said}");
    assert_eq!(failed["retryable"], true);
    let id = failed["id"].as_str().unwrap();
    session.stopped(ANN, "e1", 5);
    session.will(vec![Step::Fill(answer())]);
    let (status, trying) = again(&session, ANN, id).await;
    assert_eq!((status, &trying["title"]), (200, &failed["title"]), "{trying}");
    let next = trying["id"].as_str().unwrap();
    let (_, same) = again(&session, ANN, id).await;
    assert_eq!(same["id"], next, "two taps are one try");
    let done = ended(&session, next).await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!((session.sent(), session.titles().len()), (2, 3));
    assert_eq!(session.waiting().await, 0);
}

#[tokio::test]
async fn only_the_readers_own_failed_tidying_can_be_tried_again() {
    let session = with_tidying();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    let done = newest(&session).await["id"].as_str().unwrap().to_owned();
    let (status, refused) = again(&session, ANN, &done).await;
    assert_eq!((status, &refused["code"]), (409, &json!("ai_task_not_retryable")));
    assert_eq!(again(&session, BOB, &done).await.0, 404);
    assert_eq!(again(&session, ANN, "nothing").await.0, 404);
}

#[tokio::test]
async fn trying_again_after_the_book_was_made_private_sends_nothing() {
    let session = with_tidying();
    session.will(vec![say(&["I would rather not."])]);
    session.passes(0).await;
    let failed = newest(&session).await["id"].as_str().unwrap().to_owned();
    let hide =
        format!("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1)");
    session.world.db.execute_batch(&hide).unwrap();
    let (status, refused) = again(&session, ANN, &failed).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("ai_task_not_retryable")),
        "{refused}"
    );
    assert_eq!(session.sent(), 1);
}
