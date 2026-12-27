use wordperch_harness_api::Problem;
use wordperch_providers::questions::Answer;

use super::antigravity_voice::{behind, booth, problem, talk};
use super::common::ANN;

const NOT_YET: &str = "Live mode isn't available in this session.";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_voice_that_is_not_there_yet_gets_one_more_start() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    booth.agy.program.account().refusals = vec![NOT_YET];
    let live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    assert_eq!(booth.calls().len(), 2);
    assert_eq!(booth.asked().answer, Answer::Passed(false));
    live.close().await;
    assert_eq!(
        booth.agy.world.engine.containers(),
        before,
        "the first program is gone too"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_refusal_ends_the_start() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    booth.agy.program.account().refusals = vec![NOT_YET; 3];
    assert_eq!(problem(&voice, ANN).await, Problem::Unavailable);
    assert_eq!(booth.calls().len(), 2);
    assert_eq!(booth.agy.program.account().refusals.len(), 1);
    assert_eq!(booth.agy.world.engine.containers(), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_refusal_is_final_at_once() {
    let booth = booth().await;
    let voice = booth.on().await;
    booth.agy.program.account().refusals = vec!["Voice is not available in your location."];
    assert_eq!(problem(&voice, ANN).await, Problem::Unavailable);
    assert_eq!(booth.calls().len(), 1);
}
