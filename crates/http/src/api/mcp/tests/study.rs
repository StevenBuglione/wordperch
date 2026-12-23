use serde_json::{Value, json};

use super::private_books::{Agent, hide, library, tells_nothing};
use crate::api::ai::space::tests::world::{ANN, BOB, BOOK, OTHER_BOOK, World as Space};

async fn told(agent: &Agent<'_>, tool: &str, arguments: Value) -> Value {
    let told = agent.calls(tool, &arguments).await;
    assert_eq!(told["isError"], false, "{tool} {arguments}: {told}");
    told["structuredContent"].clone()
}

async fn error(agent: &Agent<'_>, tool: &str, arguments: Value) -> Value {
    let told = agent.calls(tool, &arguments).await;
    assert_eq!(told["isError"], true, "{tool} {arguments}: {told}");
    told["structuredContent"]["error"].clone()
}

fn book() -> Value {
    json!({"book_id": BOOK})
}

fn spent(world: &Space) -> Vec<(String, i64)> {
    let mut names = world
        .db
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type='table' AND
             (name LIKE 'ai_%' OR name LIKE 'intelligence_%' OR name LIKE 'study_prompt%') ORDER BY name",
        )
        .unwrap();
    let names: Vec<String> = names
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(names.len() > 3, "{names:?}");
    names
        .into_iter()
        .map(|name| {
            let count = world.count(&format!("SELECT count(*) FROM \"{name}\""));
            (name, count)
        })
        .collect()
}

#[tokio::test]
async fn a_study_session_starts_once_and_never_asks_an_ai_account() {
    let world = library();
    let agent = Agent::new(&world);
    let before = spent(&world);
    let first = told(&agent, "start_study_session", json!({"book_id": BOOK, "questions": 3})).await;
    assert_eq!((&first["started"], &first["answered"]), (&json!(true), &json!(0)));
    let asked = first["questions"].as_i64().unwrap();
    assert!((1..=3).contains(&asked), "{first}");
    let again = told(&agent, "start_study_session", json!({"book_id": BOOK, "questions": 9})).await;
    assert_eq!((&again["started"], &again["questions"]), (&json!(false), &json!(asked)));
    assert_eq!(
        world.count("SELECT count(*) FROM reader_study WHERE principal_id='r1'"),
        1
    );
    assert_eq!(
        world.count("SELECT count(*) FROM agent_activity WHERE tool='start_study_session'"),
        1
    );
    assert_eq!(before, spent(&world), "no request, no ledger entry, no chat");
    assert_eq!(world.requests(), 0, "no model was asked");
}

#[tokio::test]
async fn an_agent_isnt_told_the_questions() {
    let world = library();
    let started = told(&Agent::new(&world), "start_study_session", book()).await;
    let keys: Vec<&str> = started.as_object().unwrap().keys().map(String::as_str).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, ["answered", "bookId", "questions", "started", "title", "where"]);
}

#[tokio::test]
async fn an_unopened_book_starts_nothing() {
    let world = library();
    world
        .db
        .execute_batch("DELETE FROM confirmed_reading_range; DELETE FROM reading_checkpoint;")
        .unwrap();
    let agent = Agent::new(&world);
    assert_eq!(error(&agent, "start_study_session", book()).await, "study_not_ready");
    assert_eq!(world.count("SELECT count(*) FROM reader_study"), 0);
    let told = agent.calls("recap", &book()).await;
    assert_eq!(told["isError"], true, "{told}");
}

#[tokio::test]
async fn recap_material_counts_against_what_an_agent_may_quote() {
    let world = library();
    let agent = Agent::new(&world);
    let recap = told(&agent, "recap", book()).await;
    let text = recap.to_string();
    assert!(text.contains("Mara") && recap["bookId"] == BOOK, "{recap}");
    let logged = "SELECT sum(chars) FROM agent_activity WHERE book_id='work-lantern'";
    let sent = world.count(logged);
    assert!((1..=6_000).contains(&sent), "{sent}");
    assert_eq!(recap["allowanceLeft"], json!(12_000 - sent));
    world.db.execute("UPDATE agent_activity SET chars=11500", []).unwrap();
    assert_eq!(error(&agent, "recap", book()).await, "passage_allowance_used");
    let passage = json!({"book_id": BOOK, "section": 0, "length": 1000});
    let left = agent.calls("get_passage", &passage).await;
    assert!(world.count(logged) <= 12_000, "one allowance for both: {left}");
}

#[tokio::test]
async fn nothing_differs_by_what_lies_ahead_of_the_reader() {
    let mut answers = Vec::new();
    for ahead in [
        "Secret: Corvane burns the ferry.",
        "Epilogue: everyone goes home in the end, much later.",
    ] {
        let world = library();
        world
            .db
            .execute(
                "UPDATE reading_resource SET text=?||char(10)||char(10)||?||text WHERE edition_id='e1' AND href<>'one'",
                [ahead, ahead],
            )
            .unwrap();
        world
            .db
            .execute(
                "UPDATE reading_block SET end_utf16=(SELECT length(text) FROM reading_resource r
                 WHERE r.edition_id=reading_block.edition_id AND r.href=reading_block.href)",
                [],
            )
            .unwrap();
        let agent = Agent::new(&world);
        let mut all = Vec::new();
        for (tool, arguments) in [
            ("recap", book()),
            ("recap", json!({"book_id": BOOK, "from": 1, "to": 1})),
            ("recap", json!({"book_id": BOOK, "from": 2})),
            ("recap", json!({"book_id": BOOK, "to": 3})),
            ("recap", json!({"book_id": BOOK, "to": 900})),
            ("recap", json!({"book_id": BOOK, "from": 900})),
            ("start_study_session", book()),
            ("start_study_session", book()),
        ] {
            let answer = agent.calls(tool, &arguments).await.to_string();
            let secrets = ["Corvane", "Epilogue", "Jory Vale", "Secret"];
            assert!(
                !secrets.iter().any(|secret| answer.contains(secret)),
                "{tool}: {answer}"
            );
            all.push(answer);
        }
        assert!(all[2].contains("passage_not_read"), "{}", all[2]);
        assert_eq!(all[2], all[5], "a chapter ahead is refused like one that isn't there");
        let unspent = |answer: &str| answer.split("allowanceLeft").next().map(str::to_owned);
        assert_eq!(unspent(&all[3]), unspent(&all[4]), "a range stops at their place alike");
        answers.push(all);
    }
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn study_and_recaps_answer_alike_with_a_private_book_and_without_it() {
    let mut answers = Vec::new();
    for there in [true, false] {
        let world = library();
        if there {
            hide(&world, OTHER_BOOK);
        } else {
            world
                .db
                .execute_batch(
                    "DELETE FROM reader_note WHERE book_id='work-river';
                     DELETE FROM confirmed_reading_range WHERE edition_id='e2';
                     DELETE FROM reading_checkpoint WHERE edition_id='e2';",
                )
                .unwrap();
        }
        let agent = Agent::new(&world);
        let mut all = Vec::new();
        for (tool, arguments) in [
            ("recap", book()),
            ("start_study_session", book()),
            ("start_study_session", book()),
        ] {
            let answer = agent.calls(tool, &arguments).await.to_string();
            tells_nothing(tool, &answer);
            all.push(answer);
        }
        answers.push(all);
    }
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn one_readers_session_isnt_anothers() {
    let world = library();
    world.read(BOB, "e1", "one", 900);
    let (ann, bob) = (Agent::new(&world), Agent::named(&world, BOB, "Bob's", true));
    assert_eq!(told(&ann, "start_study_session", book()).await["started"], true);
    assert_eq!(told(&bob, "start_study_session", book()).await["started"], true);
    for reader in [ANN, BOB] {
        let own = format!("SELECT count(*) FROM reader_study WHERE principal_id='{reader}'");
        assert_eq!(world.count(&own), 1, "{reader}");
    }
}
