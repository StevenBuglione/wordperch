#![expect(clippy::expect_used, reason = "contract tests fail by panicking")]

use crate::{
    AccountState, Conversation, Failure, Harness, Input, Operation, OperationKind, Outcome, Output, Problem, Session,
    Task,
};

const KINDS: [OperationKind; 4] = [
    OperationKind::Account,
    OperationKind::Models,
    OperationKind::Task,
    OperationKind::Conversation,
];

fn operation(kind: OperationKind, tasks: &[String]) -> Operation {
    match kind {
        OperationKind::Account => Operation::Account,
        OperationKind::Models => Operation::Models(None),
        OperationKind::Task => Operation::Task(Task {
            name: tasks.first().cloned().unwrap_or_else(|| "explain".to_owned()),
            instructions: "Answer from the passage.".to_owned(),
            prompt: "Mara left the key beside the river.".to_owned(),
            ..Task::default()
        }),
        OperationKind::Conversation => Operation::Conversation(Conversation {
            instructions: "Answer from the passage.".to_owned(),
            context: "Mara left the key beside the river.".to_owned(),
            language: "en".to_owned(),
            ..Conversation::default()
        }),
    }
}

async fn each(harness: &dyn Harness) -> Vec<(OperationKind, Box<dyn Session>)> {
    let support = harness.support().await.expect("the translator describes itself");
    let mut open = Vec::new();
    for kind in &support.operations {
        let (session, outputs) = harness
            .open(operation(*kind, &support.tasks))
            .await
            .expect("a declared operation opens");
        if ending(&outputs).is_none() {
            open.push((*kind, session));
        }
    }
    open
}

fn ending(outputs: &[Output]) -> Option<&Outcome> {
    outputs.iter().find_map(|output| match output {
        Output::Ended(outcome) => Some(outcome),
        Output::Write(_)
        | Output::CloseInput
        | Output::Started(_)
        | Output::Reference(_)
        | Output::Answer { .. }
        | Output::Reasoning { .. }
        | Output::Heard { .. }
        | Output::Audio { .. }
        | Output::Proposed { .. }
        | Output::Called { .. }
        | Output::Work { .. }
        | Output::UsedTool(_)
        | Output::Usage(_)
        | Output::Account(_)
        | Output::Models(_)
        | Output::Question(_) => None,
    })
}

pub async fn it_describes_what_it_can_do(harness: &dyn Harness) {
    let support = harness.support().await.expect("the translator describes itself");
    assert_eq!(support.revision, 2, "written for a revision this contract has");
    assert!(!support.operations.is_empty(), "it supports at least one operation");
    let tasks = support.operations.contains(&OperationKind::Task);
    assert_eq!(tasks, !support.tasks.is_empty(), "tasks are named if it runs tasks");
}

pub async fn it_refuses_an_operation_it_does_not_support(harness: &dyn Harness) {
    let support = harness.support().await.expect("the translator describes itself");
    for kind in KINDS.iter().filter(|kind| !support.operations.contains(kind)) {
        let (_, outputs) = harness
            .open(operation(*kind, &support.tasks))
            .await
            .expect("an unsupported operation is answered");
        assert!(
            matches!(
                ending(&outputs),
                Some(Outcome::Failed(Failure {
                    problem: Problem::Unsupported,
                    ..
                }))
            ),
            "{kind:?} should end as unsupported, not {outputs:?}"
        );
    }
}

pub async fn a_program_that_exits_early_ends_the_session_as_a_failure(harness: &dyn Harness) {
    for code in [None, Some(1)] {
        for (kind, mut session) in each(harness).await {
            let outputs = session.handle(Input::Exited(code)).await.expect("an exit is handled");
            let nobody_is_signed_in = kind == OperationKind::Account
                && code.is_some()
                && outputs.contains(&Output::Account(AccountState::SignedOut));
            assert!(
                nobody_is_signed_in || matches!(ending(&outputs), Some(Outcome::Failed(_))),
                "{kind:?} should fail when its program exits with {code:?}, not {outputs:?}"
            );
            assert!(!session.is_open());
        }
    }
}

pub async fn a_stopped_session_ends_once_its_program_has(harness: &dyn Harness) {
    for (kind, mut session) in each(harness).await {
        let mut outputs = session.handle(Input::Stop).await.expect("a stop is handled");
        if session.is_open() {
            outputs.extend(session.handle(Input::Exited(None)).await.expect("an exit is handled"));
        }
        assert!(ending(&outputs).is_some(), "{kind:?} never ended after it was stopped");
    }
}

pub async fn lines_it_does_not_know_are_not_fatal_to_wordperch(harness: &dyn Harness) {
    for (kind, mut session) in each(harness).await {
        for line in [
            "",
            "warning: something",
            "{}",
            "[1,2",
            r#"{"method":"unknown/notice","params":null}"#,
        ] {
            if session.is_open() {
                let handled = session.handle(Input::Line(line.to_owned())).await;
                assert!(handled.is_ok(), "{kind:?} broke on {line:?}: {handled:?}");
            }
        }
    }
}
