use serde_json::json;

use super::super::super::ai::space::tests::script::{Step, say};
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK};
use super::{again, answer, ended, newest, with_tidying};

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
