use serde_json::{Value, json};
use wordperch_harness::contract::{self, Checked, Finding, Said, StandIn};
use wordperch_harness::{
    AccountState, Failure, Input, Operation, OperationKind, Output, Problem, REVISION, Replies, Support, ToolCall,
    Translator,
};

const PROMISES_MORE: u8 = 1;
const SAYS_NOTHING: u8 = 2;
const SILENT: u8 = 3;
const NEVER_ENDS: u8 = 4;
const USES_A_TOOL: u8 = 5;
const SPEAKS_FREELY: u8 = 6;
const TRUSTS_THE_END: u8 = 7;
const IGNORES_THE_END: u8 = 8;
const FORGETS_THE_ACCOUNT: u8 = 9;
const FINISHES_WHEN_STOPPED: u8 = 10;

fn manifest() -> String {
    let launch = |argument: &str| {
        json!({"arguments": [argument],
            "protocol": {"kind": "LINES", "lines": [{"ask": "$text"}]}})
    };
    json!({"id": "small", "name": "Small", "version": "1.0.0", "api": 2, "apiMinor": 1, "permissions": [],
        "provides": [{"contract": "agent-harness", "version": 1}],
        "data": {"sends": "Text", "to": "Example", "kept": "Nothing", "paidBy": "READER", "signIn": "READER"},
        "harness": {"program": "small", "task": launch("answer"), "account": launch("who"), "supply": {
            "name": "Small", "vendor": "Example", "terms": "https://example.com/terms", "version": "1.0.0",
            "downloads": {"linux/amd64": {"source": "https://example.com/small", "sha256": "0".repeat(64)}},
            "hosts": ["api.example.com"], "tasks": ["ask"], "limits": {"memoryMiB": 256, "processes": 16},
            "signIn": {"kind": "DEVICE_CODE", "arguments": ["login"], "host": "auth.example.com"}}}})
    .to_string()
}

struct Small<const FAULT: u8> {
    account: bool,
    stopping: bool,
}

impl<const FAULT: u8> Translator for Small<FAULT> {
    fn support() -> Support {
        Support {
            revision: REVISION,
            operations: vec![OperationKind::Task, OperationKind::Account],
            tasks: vec![if FAULT == PROMISES_MORE { "explain" } else { "ask" }.into()],
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
            tools: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        let account = operation == Operation::Account;
        let question = if account { "who" } else { "where" };
        if FAULT == SPEAKS_FREELY {
            replies.send(&json!({ "run": question }));
        }
        replies.send(&json!({ "ask": question }));
        Ok(Self {
            account,
            stopping: false,
        })
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(line) => self.line(&line, replies),
            Input::Stop if FAULT == FINISHES_WHEN_STOPPED => replies.finish("stopped"),
            Input::Stop => self.stopping = true,
            Input::Exited(_) if FAULT == IGNORES_THE_END => {}
            Input::Exited(_) if FAULT == TRUSTS_THE_END => replies.finish("done"),
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => replies.fail(Problem::Failed.because("ended early")),
            Input::Audio(_) | Input::Text(_) | Input::Interrupt | Input::ToolResult(_) => {}
        }
    }
}

impl<const FAULT: u8> Small<FAULT> {
    fn line(&self, line: &str, replies: &mut Replies) {
        let message: Value = serde_json::from_str(line).unwrap_or_default();
        let Some(text) = message.get("answer").and_then(Value::as_str) else {
            return;
        };
        if self.account {
            if FAULT != FORGETS_THE_ACCOUNT {
                replies.push(Output::Account(AccountState::Connected));
            }
            return replies.finish("");
        }
        if FAULT == USES_A_TOOL {
            replies.push(Output::ToolCall(ToolCall {
                id: "1".into(),
                name: "shell".into(),
                arguments: "{}".into(),
            }));
        }
        if FAULT != SILENT {
            replies.answer(1, text, false);
        }
        if FAULT != NEVER_ENDS {
            replies.finish(if FAULT == SAYS_NOTHING { "" } else { text });
        }
    }
}

struct Program;

impl StandIn for Program {
    fn start(_: &[String]) -> (Self, Said) {
        (Self, Said::default().line("starting"))
    }

    fn read(&mut self, _: &str) -> Said {
        Said::default().line(json!({"answer": "By the river."}).to_string())
    }
}

type Check = fn(&str) -> Checked;

fn checks<const FAULT: u8>() -> [Check; 8] {
    [
        contract::the_manifest_declares_it::<Small<FAULT>, Program>,
        contract::every_task_gets_a_whole_answer::<Small<FAULT>, Program>,
        contract::streaming_is_what_it_says::<Small<FAULT>, Program>,
        contract::it_asks_for_no_tool_the_task_does_not_allow::<Small<FAULT>, Program>,
        contract::a_program_that_ends_early_is_a_failure::<Small<FAULT>, Program>,
        contract::output_it_cannot_read_is_never_an_answer::<Small<FAULT>, Program>,
        contract::stopping_ends_the_session::<Small<FAULT>, Program>,
        contract::the_account_is_read::<Small<FAULT>, Program>,
    ]
}

fn found<const FAULT: u8>() -> Vec<Finding> {
    let json = manifest();
    let checks = checks::<FAULT>().into_iter();
    checks
        .filter_map(|check| contract::run(|| check(&json)).err())
        .collect()
}

fn assert_found<const FAULT: u8>(expected: &str) {
    let found = found::<FAULT>();
    assert!(
        found
            .iter()
            .any(|one| one.contract == "agent-harness" && one.problem.contains(expected) && !one.fix.is_empty()),
        "{expected}: {found:?}"
    );
}

#[test]
fn a_translator_that_keeps_the_contract_passes() {
    assert_eq!(found::<0>(), Vec::new());
}

#[test]
fn each_broken_promise_is_found() {
    assert_found::<PROMISES_MORE>("promises the task ask");
    assert_found::<SAYS_NOTHING>("the answer to ask is empty");
    assert_found::<SILENT>("streaming is true");
    assert_found::<NEVER_ENDS>("never ended");
    assert_found::<USES_A_TOOL>("allows no tool");
    assert_found::<SPEAKS_FREELY>("which the manifest doesn't list");
    assert_found::<TRUSTS_THE_END>("ended without an answer");
    assert_found::<IGNORES_THE_END>("stayed open");
    assert_found::<FORGETS_THE_ACCOUNT>("didn't say who is signed in");
    assert_found::<FINISHES_WHEN_STOPPED>("a stopped task ended with");
}
