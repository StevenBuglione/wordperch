use std::time::Duration;

use rusqlite::params;
use serde_json::{Value, json};
use wordperch_intelligence_api::assistant::models::TIDY;
use wordperch_intelligence_api::tasks::model::{Status, TaskKind};
use wordperch_intelligence_api::tasks::store::Start;
use wordperch_intelligence_api::usage::NOTES_A_DAY;

use super::super::step_aside;
use super::{ANN, BOOK, HOUR, QUIET, Session, Step, again, answer, desk, ended, newest, say};

const DAY: i64 = 24 * HOUR;

fn used(session: &Session, task: &str, times: i64) {
    for at in 0..times {
        session
            .world
            .db
            .execute(
                "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
                 VALUES(?,?,?,?,'m','local','completed',?)",
                params![ANN, format!("{task}-{at}"), BOOK, task, session.at - 60 - at],
            )
            .unwrap();
    }
}

fn refused(session: &Session, provider: &str) {
    session
        .world
        .db
        .execute(
            "INSERT INTO ai_task(id,principal_id,kind,status,origin,title,provider,started_at,finished_at,problem)
             VALUES('chat',?1,'ask','refused','reader','Question',?2,?3,?3,'claude_quota')",
            params![
                ANN,
                json!({"id": provider, "label": "A plan", "monogram": "P"}).to_string(),
                (session.at - 60) * 1_000
            ],
        )
        .unwrap();
}

fn prefers(session: &Session, model: &str) {
    session
        .world
        .db
        .execute(
            "INSERT OR REPLACE INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?)",
            params![ANN, json!({"defaultModel": model}).to_string()],
        )
        .unwrap();
}

async fn home(session: &Session) -> Value {
    desk::get(&session.world, ANN, "me/notebook").await
}

#[tokio::test]
async fn six_times_in_a_day_is_the_most_and_the_rest_waits_for_the_next() {
    let session = Session::new();
    used(&session, TIDY, NOTES_A_DAY);
    session.passes(0).await;
    assert_eq!((session.sent(), session.jobs("done")), (0, 0));
    assert_eq!(home(&session).await["resting"], "daily");
    assert_eq!(session.waiting().await, 2, "nothing is lost");
    session.will(vec![Step::Fill(answer())]);
    session.passes(DAY).await;
    assert_eq!((session.sent(), session.titles().len()), (1, 3));
    let after = home(&session).await;
    assert!(after.get("resting").is_none(), "nothing waits any more: {after}");
}

#[tokio::test]
async fn five_times_leaves_room_for_one_and_other_requests_are_not_counted() {
    let session = Session::new();
    used(&session, TIDY, NOTES_A_DAY - 1);
    used(&session, "ask", 40);
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!((session.sent(), session.titles().len()), (1, 3));
}

#[tokio::test]
async fn notes_rest_for_a_day_after_the_account_refused_anything() {
    let session = Session::new();
    refused(&session, "account:large");
    session.passes(0).await;
    assert_eq!((session.sent(), session.jobs("done")), (0, 0));
    assert_eq!(home(&session).await["resting"], "plan");
    session.will(vec![Step::Fill(answer())]);
    session.passes(DAY).await;
    assert_eq!((session.sent(), session.titles().len()), (1, 3));
}

#[tokio::test]
async fn only_a_refusal_from_the_account_the_reader_chose_stops_notes() {
    for (account, sent) in [("account:another", 1), ("account:large", 0)] {
        let session = Session::new();
        prefers(&session, "account:large");
        refused(&session, account);
        session.will(vec![Step::Fill(answer())]);
        session.passes(0).await;
        assert_eq!(session.sent(), sent, "{account} refused");
    }
}

#[tokio::test]
async fn notes_leave_the_last_fifth_of_a_limit_to_the_reader() {
    for (asked, sent) in [(3, 1), (4, 0)] {
        let session = Session::new();
        session
            .world
            .db
            .execute(
                "INSERT OR REPLACE INTO reader_permission(principal_id,updated_at,intelligence,daily_requests)
                 VALUES(?,1,1,5)",
                [ANN],
            )
            .unwrap();
        used(&session, "ask", asked);
        session.will(vec![Step::Fill(answer())]);
        session.passes(0).await;
        assert_eq!(session.sent(), sent, "{asked} of 5 used");
    }
}

#[tokio::test]
async fn notes_a_full_plan_refused_are_written_the_next_day_by_themselves() {
    let session = Session::new();
    session.will(vec![say(&["I would rather not."])]);
    session.passes(0).await;
    session
        .world
        .db
        .execute(
            "UPDATE ai_task SET status='refused', problem='claude_quota' WHERE kind='tidy'",
            [],
        )
        .unwrap();
    session.passes(HOUR).await;
    assert_eq!(session.sent(), 1, "no new try that day");
    assert_eq!(home(&session).await["resting"], "plan");
    session.will(vec![Step::Fill(answer())]);
    session.passes(DAY + HOUR).await;
    assert_eq!((session.sent(), session.titles().len()), (2, 3));
    session.passes(DAY + 2 * HOUR).await;
    assert_eq!(session.sent(), 2);
}

#[tokio::test]
async fn a_chat_that_starts_while_notes_are_written_goes_first_and_the_notes_come_later() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    let threads = session.world.api.threads().unwrap();
    let chatting = async {
        session.world.script.reached.notified().await;
        let mut start = Start::new(Some(ANN.to_owned()), "chat", TaskKind::Ask, "Question");
        start.status = Status::Running;
        threads.tasks().start(start).unwrap()
    };
    let ((), chat) = tokio::join!(session.passes(0), chatting);
    let recent = session.world.get(ANN, "me/ai/tasks").await["recent"].clone();
    let waited = &recent[0];
    assert_eq!(
        (&waited["status"], &waited["refusal"]["code"]),
        (&json!("refused"), &json!("notebook_notes_waited")),
        "{waited}"
    );
    assert_eq!((session.titles().len(), session.jobs("failed")), (0, 0));
    session.passes(2 * QUIET).await;
    assert_eq!(session.sent(), 1, "the chat is still going");
    chat.end(Status::Done, None);
    session.will(vec![Step::Fill(answer())]);
    session.passes(60).await;
    assert_eq!(session.sent(), 1, "not straight after");
    session.passes(2 * QUIET).await;
    assert_eq!((session.sent(), session.titles().len()), (2, 3));
}

#[tokio::test]
async fn turning_the_account_off_ends_the_notes_and_none_are_lost() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    let every = ["small", "large", "strict", "paid"];
    let switching = async {
        session.world.script.reached.notified().await;
        session.world.script.turned_off.lock().unwrap().extend(every);
    };
    let ending = async { tokio::join!(session.passes(0), switching) };
    tokio::time::timeout(Duration::from_secs(60), ending)
        .await
        .expect("they end at once, not when the account gives up");
    let open = "SELECT count(*) FROM ai_operation WHERE state='started'";
    assert_eq!(session.world.count(open), 0, "its receipt is closed");
    assert_eq!((session.sent(), session.titles().len()), (1, 0));
    session.passes(2 * DAY).await;
    assert_eq!(
        (session.sent(), session.waiting().await),
        (1, 2),
        "nothing more is sent"
    );
    let stopped = newest(&session).await;
    assert_eq!(stopped["retryable"], true, "{stopped}");
    session.world.script.turned_off.lock().unwrap().clear();
    session.will(vec![Step::Fill(answer())]);
    let (_, trying) = again(&session, ANN, stopped["id"].as_str().unwrap()).await;
    ended(&session, trying["id"].as_str().unwrap()).await;
    assert_eq!((session.sent(), session.titles().len()), (2, 3));
    assert_eq!(session.waiting().await, 0);
}

#[tokio::test]
async fn a_call_waits_until_the_notes_have_let_go_of_the_account() {
    let session = Session::new();
    session.will(vec![Step::Hang]);
    let calling = async {
        session.world.script.reached.notified().await;
        step_aside(&session.world.api, "someone-else").await;
        assert_eq!(session.jobs("running"), 1, "another reader's call stops nothing");
        step_aside(&session.world.api, ANN).await;
    };
    tokio::join!(session.passes(0), calling);
    assert_eq!(newest(&session).await["refusal"]["code"], "notebook_notes_waited");
    let open = "SELECT count(*) FROM ai_operation WHERE state='started'";
    assert_eq!(session.world.count(open), 0, "its receipt is closed");
}

#[tokio::test]
async fn only_the_first_notes_say_who_wrote_them() {
    let session = Session::new();
    session.will(vec![Step::Fill(answer())]);
    session.passes(0).await;
    assert_eq!(home(&session).await["worthKnowing"]["first"], true);
    session
        .world
        .db
        .execute(
            "INSERT INTO notebook_change(id,principal_id,operation,request,origin,did,created_at)
             SELECT 'before',principal_id,'before',request,origin,did,created_at-1 FROM notebook_change LIMIT 1",
            [],
        )
        .unwrap();
    let later = home(&session).await;
    assert!(later["worthKnowing"].get("first").is_none(), "{later}");
}
