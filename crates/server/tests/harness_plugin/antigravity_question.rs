use wordperch_harness_api::Problem;
use wordperch_intelligence::providers::plugged::voice::{OWNER_ONLY, UNANSWERED};
use wordperch_intelligence::providers::questions::Answer;

use super::antigravity::First;
use super::antigravity_voice::{Booth, behind, booth, code, problem, talk};
use super::command;
use super::common::{ANN, BOB};

fn told(booth: &Booth) -> Vec<serde_json::Value> {
    let calls = booth.calls();
    let told = calls
        .iter()
        .map(|spec| serde_json::from_str::<serde_json::Value>(command(spec).first().unwrap()).unwrap());
    told.map(|told| told.get("answer").cloned().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_waits_for_the_owners_answer_and_passes_on_exactly_that() {
    for choice in [false, true] {
        let booth = booth().await;
        booth.allow();
        let asked = booth.asked();
        assert_eq!((asked.answer, asked.vendor.as_str()), (Answer::Waiting, "Google"));
        assert!(asked.reach.contains("everywhere you use Antigravity"));
        assert_eq!(booth.refused(ANN).await, Some(UNANSWERED));
        assert_eq!(problem(&booth.voice().await, ANN).await, Problem::Account);
        assert_eq!(
            told(&booth),
            Vec::<serde_json::Value>::new(),
            "nothing starts before an answer"
        );

        assert!(
            code(booth.answer(choice)).ends_with("agreement_required"),
            "the terms come first"
        );
        booth.agree();
        booth.answer(choice).unwrap();
        assert_eq!(booth.asked().answer, Answer::Given(choice));
        assert_eq!(booth.refused(ANN).await, None);

        let live = booth.voice().await.open(ANN, talk(), Some(behind())).await.unwrap();
        live.close().await;
        assert_eq!(told(&booth), [serde_json::json!(choice)]);
        assert_eq!(booth.asked().answer, Answer::Passed(choice));
        assert!(
            code(booth.answer(!choice)).ends_with("agreement_changed"),
            "Google holds it now"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_question_is_the_owners_alone_and_names_its_text() {
    let booth = booth().await;
    let ask = |reader: &str, owner: bool| booth.accounts.question(&booth.id, reader, owner).unwrap();
    assert_eq!(ask(BOB, false), None);
    assert!(ask(ANN, true).is_some(), "an owner may answer before turning voice on");
    booth.allow();
    booth.agree();
    assert!(ask(ANN, false).is_some(), "the reader who has the voice");
    assert_eq!(ask(BOB, true), None, "another admin");
    let version = booth.asked().version;
    let answer = |reader: &str, version: &str| booth.accounts.answer_question(&booth.id, reader, true, version, true);
    assert_eq!(code(answer(BOB, &version)), OWNER_ONLY);
    assert!(code(answer(ANN, "another text")).ends_with("agreement_changed"));
    assert_eq!(booth.accounts.question("p1", ANN, true).unwrap(), None);
    assert_eq!(booth.asked().answer, Answer::Waiting);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_that_already_answered_is_not_shown_as_wordperchs_choice() {
    let booth = booth().await;
    let voice = booth.on().await;
    booth.agy.program.account().first = First::Settled;
    let live = voice.open(ANN, talk(), Some(behind())).await.unwrap();
    live.close().await;
    assert_eq!(booth.asked().answer, Answer::Elsewhere);
    assert!(code(booth.answer(true)).ends_with("agreement_changed"));
    assert_eq!(booth.refused(ANN).await, None, "voice still works");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_or_changed_page_ends_the_start_with_plain_words() {
    let booth = booth().await;
    let voice = booth.on().await;
    let before = booth.agy.world.engine.containers();
    for (first, detail) in [
        (
            First::Unknown,
            "showed a screen WordPerch doesn't know, so its voice was stopped (colors)",
        ),
        (
            First::Changed,
            "asked its first question differently than WordPerch knows, so its voice was stopped (terms: mark)",
        ),
    ] {
        booth.agy.program.account().first = first;
        let failure = voice.open(ANN, talk(), Some(behind())).await.unwrap_err();
        assert_eq!(failure.problem, Problem::Unsupported);
        assert_eq!(failure.detail.as_deref(), Some(detail));
        assert_eq!(booth.agy.world.engine.containers(), before);
        assert_eq!(
            booth.asked().answer,
            Answer::Given(false),
            "the answer was not passed on"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signing_out_forgets_the_answer() {
    let booth = booth().await;
    booth.on().await;
    let connections = std::sync::Arc::clone(&booth.accounts.get(&booth.id).unwrap().connections);
    assert!(connections.disconnect(ANN).await.unwrap());
    assert_eq!(booth.asked().answer, Answer::Waiting);
    booth.agy.sign_in(ANN).await;
    assert_eq!(
        booth.refused(ANN).await,
        Some(UNANSWERED),
        "a new sign-in is asked again"
    );
}
