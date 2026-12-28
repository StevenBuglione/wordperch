use http_body_util::BodyExt as _;

use super::*;

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod numbers;

const ANN: Owner<'static> = Owner::new("ann", "s1");

fn page(mode: &str, message: &str) -> StudyPage {
    StudyPage {
        message: Some(message.into()),
        ..StudyPage::of(mode)
    }
}

fn said(code: &str) -> String {
    plan::study_problem(code).message.unwrap()
}

async fn lines(response: Response) -> Vec<String> {
    let body = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(body.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

async fn two_partials(emit: plan::Emit) -> Result<StudyPage, Stop> {
    emit.send(page("recap", "one")).unwrap();
    tokio::task::yield_now().await;
    emit.send(page("recap", "two")).unwrap();
    Ok(page("recap", "done"))
}

fn refused_after_one(emit: plan::Emit) -> std::pin::Pin<Box<dyn Future<Output = Result<StudyPage, Stop>> + Send>> {
    Box::pin(async move {
        emit.send(page("recap", "one")).unwrap();
        Err(Stop::Fail(Error::Failure("openrouter_unavailable")))
    })
}

#[tokio::test]
async fn a_study_stream_shows_partial_pages_in_order_before_the_last() {
    let work: Work = Box::new(|emit| Box::pin(two_partials(emit)));
    let got = lines(stream(page("recap", "first"), Some(work))).await;
    let expected: Vec<String> = ["first", "one", "two", "done"]
        .iter()
        .map(|m| line(&page("recap", m)).trim_end().to_owned())
        .collect();
    assert_eq!(got, expected);

    let refused: Work = Box::new(refused_after_one);
    let got = lines(stream(page("recap", "first"), Some(refused))).await;
    assert_eq!(got.len(), 3);
    assert!(got[2].contains("OpenRouter isn"));

    let broken: Work = Box::new(|_| Box::pin(async { Err(Stop::Fail(Error::Internal("broken"))) }));
    assert_eq!(lines(stream(page("recap", "first"), Some(broken))).await.len(), 1);
}

#[test]
fn a_failed_study_says_what_happened() {
    assert!(said("claude_account").starts_with("Your Claude plan"));
    assert!(said("codex_unavailable").starts_with("ChatGPT didn"));
    assert!(said(STALE).starts_with("Your reading place or AI settings changed"));
    assert!(!said("openrouter_account").contains("<S>"));
    let code = |code: &str| plan::study_problem(code).code.unwrap();
    assert_eq!(code("claude_account"), "claude_account");
    assert_eq!(code("invalid_question"), "intelligence_conflict");
}

fn account() -> wordperch_intelligence_api::study::operations::Account {
    let provider = wordperch_intelligence_api::tasks::model::TaskProvider {
        id: "account:openrouter".into(),
        label: "OpenRouter".into(),
        monogram: "O".into(),
        account: None,
        model: Some("synthetic/a".into()),
        via: None,
        free: false,
        plan: None,
    };
    let route = wordperch_intelligence_api::gate::Route {
        id: "openrouter".into(),
        charge: "unknown".into(),
        paid: true,
        free_terms: false,
        by_use: true,
        provider,
        recipient: "openrouter".into(),
    };
    wordperch_intelligence_api::study::operations::Account {
        choice: wordperch_intelligence_api::gate::Choice {
            route,
            model: "synthetic/a".into(),
            preferences: 0,
            book: 0,
            task: "recap".into(),
        },
        payer: "personal-credits".into(),
        label: "OpenRouter".into(),
    }
}

#[test]
fn a_comparison_asks_the_first_question_again_of_another_model() {
    const FIRST: &str = "5eedd200-0000-4000-8000-000000000001";
    let ops = Operations::<crate::Tested>::default();
    let request = StudyRequest {
        operation_id: Some(FIRST.into()),
        choice: Some("account:openrouter".into()),
        ..StudyRequest::default()
    };
    let planned = |allowed: bool, account| wordperch_intelligence_api::study::operations::Plan {
        preview: StudyPage::of("recap"),
        edition: "e1".into(),
        proof: "p".into(),
        account,
        dispatch: true,
        comparison_allowed: allowed,
        cost: None,
    };
    ops.prepare(ANN, "b1", &request, &planned(true, Some(account())), 100)
        .unwrap();
    let first = ops.lookup(ANN, FIRST, None, None, 100).unwrap().unwrap();
    let again = StudyRequest {
        operation_id: Some("5eedd200-0000-4000-8000-000000000002".into()),
        compare_to: Some(FIRST.into()),
        choice: Some("account:claude".into()),
        ..request.clone()
    };
    assert!(plan::comparable::<crate::Tested>(&first, &again, FIRST));
    let same_model = StudyRequest {
        choice: request.choice.clone(),
        ..again.clone()
    };
    assert!(
        !plan::comparable::<crate::Tested>(&first, &same_model, FIRST),
        "a second model"
    );
    let other_question = StudyRequest {
        depth: "deep".into(),
        ..again.clone()
    };
    assert!(
        !plan::comparable::<crate::Tested>(&first, &other_question, FIRST),
        "the same question"
    );

    let closed = "5eedd200-0000-4000-8000-000000000003";
    let unallowed = StudyRequest {
        operation_id: Some(closed.into()),
        ..request.clone()
    };
    ops.prepare(ANN, "b1", &unallowed, &planned(false, Some(account())), 100)
        .unwrap();
    let first = ops.lookup(ANN, closed, None, None, 100).unwrap().unwrap();
    assert!(!plan::comparable::<crate::Tested>(
        &first,
        &StudyRequest {
            compare_to: Some(closed.into()),
            ..again.clone()
        },
        closed
    ));

    let passages = "5eedd200-0000-4000-8000-000000000004";
    let alone = StudyRequest {
        operation_id: Some(passages.into()),
        ..request
    };
    ops.prepare(ANN, "b1", &alone, &planned(true, None), 100).unwrap();
    let first = ops.lookup(ANN, passages, None, None, 100).unwrap().unwrap();
    assert!(
        !plan::comparable::<crate::Tested>(
            &first,
            &StudyRequest {
                compare_to: Some(passages.into()),
                ..again
            },
            passages
        ),
        "a model's answer"
    );
}
