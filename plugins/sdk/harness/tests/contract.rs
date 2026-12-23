use serde_json::{Value, json};
use wordperch_harness::contract::{self, Checked, Finding, Said, StandIn};
use wordperch_harness::{
    AccountState, Failure, Input, Operation, OperationKind, Output, Problem, REVISION, Replies, Support, Tools,
    Translator,
};

const PROMISES_MORE: u8 = 1;
const SAYS_NOTHING: u8 = 2;
const SILENT: u8 = 3;
const NEVER_ENDS: u8 = 4;
const USES_ANY_TOOL: u8 = 5;
const SPEAKS_FREELY: u8 = 6;
const TRUSTS_THE_END: u8 = 7;
const IGNORES_THE_END: u8 = 8;
const FORGETS_THE_ACCOUNT: u8 = 9;
const FINISHES_WHEN_STOPPED: u8 = 10;
const LEAVES_TOOLS_OUT: u8 = 11;
const HIDES_TOOLS: u8 = 12;
const REFUSES_TOOLS: u8 = 13;
const SHORTENS: u8 = 14;
const THINKS_UNDECLARED: u8 = 15;
const HIDES_THINKING: u8 = 16;
const GOES_ON: u8 = 17;

fn manifest() -> String {
    let protocol =
        json!({"kind": "LINES", "lines": [{"ask": "$text"}, {"ask": "$text", "tools": ["$toolsUrl", "$toolsToken"]}]});
    let task = json!({"arguments": ["answer"], "thinking": "SUMMARY", "protocol": protocol});
    let account = json!({"arguments": ["who"], "protocol": protocol});
    json!({"id": "small", "name": "Small", "version": "1.0.0", "api": 2, "apiMinor": 3, "permissions": [],
        "provides": [{"contract": "agent-harness", "version": 1}],
        "data": {"sends": "Text", "to": "Example", "kept": "Nothing", "paidBy": "READER", "signIn": "READER"},
        "harness": {"program": "small", "task": task, "account": account, "supply": {
            "name": "Small", "vendor": "Example", "terms": "https://example.com/terms", "version": "1.0.0",
            "downloads": {"linux/amd64": {"source": "https://example.com/small", "sha256": "0".repeat(64)}},
            "hosts": ["api.example.com"], "tasks": ["ask"], "limits": {"memoryMiB": 256, "processes": 16},
            "signIn": {"kind": "DEVICE_CODE", "arguments": ["login"], "host": "auth.example.com"}}}})
    .to_string()
}

struct Small<const FAULT: u8> {
    tools: Option<Tools>,
    stopping: bool,
}

impl<const FAULT: u8> Translator for Small<FAULT> {
    fn support() -> Support {
        Support {
            revision: REVISION,
            operations: vec![OperationKind::Task, OperationKind::Account],
            tasks: vec![if FAULT == PROMISES_MORE { "explain" } else { "ask" }.into()],
            streaming: true,
            reasoning: FAULT != THINKS_UNDECLARED,
            chooses_model: false,
            images: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        if FAULT == SPEAKS_FREELY {
            replies.send(&json!({ "run": "anything" }));
        }
        let task = if let Operation::Task(task) = operation {
            Some(task)
        } else {
            None
        };
        if let Some(task) = &task {
            let prompt = if FAULT == SHORTENS {
                "Where is the key?"
            } else {
                &task.prompt
            };
            let tools = [&task.tools.url, &task.tools.token];
            replies.send(&if FAULT == LEAVES_TOOLS_OUT {
                json!({ "ask": prompt })
            } else {
                json!({ "ask": prompt, "tools": tools })
            });
        } else {
            replies.send(&json!({ "ask": "who" }));
        }
        Ok(Self {
            tools: task.map(|task| task.tools),
            stopping: false,
        })
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match input {
            Input::Line(_) if self.stopping && FAULT != GOES_ON => {}
            Input::Line(line) => self.line(&line, replies),
            Input::Stop if FAULT == FINISHES_WHEN_STOPPED => replies.finish("stopped"),
            Input::Stop => self.stopping = true,
            Input::Exited(_) if FAULT == IGNORES_THE_END => {}
            Input::Exited(_) if FAULT == TRUSTS_THE_END => replies.finish("done"),
            Input::Exited(_) if self.stopping => replies.fail(Problem::Cancelled.because("was stopped")),
            Input::Exited(_) => replies.fail(Problem::Failed.because("ended early")),
            Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt => {}
        }
    }
}

impl<const FAULT: u8> Small<FAULT> {
    fn line(&self, line: &str, replies: &mut Replies) {
        let message: Value = serde_json::from_str(line).unwrap_or_default();
        if let (Some(tools), Some(name)) = (&self.tools, message.get("tool").and_then(Value::as_str)) {
            match tools.known(name).filter(|_| FAULT != REFUSES_TOOLS) {
                Some(_) if FAULT == HIDES_TOOLS => {}
                Some(tool) => replies.used_tool(tool),
                None if FAULT == USES_ANY_TOOL => {}
                None => replies.fail(Problem::NotAllowed.because("used another tool")),
            }
        }
        if let Some(thought) = message.get("thought").and_then(Value::as_str)
            && FAULT != HIDES_THINKING
        {
            replies.reasoning(thought, true);
        }
        let Some(text) = message.get("answer").and_then(Value::as_str) else {
            return;
        };
        if self.tools.is_none() {
            if FAULT != FORGETS_THE_ACCOUNT {
                replies.push(Output::Account(AccountState::Connected));
            }
            return replies.finish("");
        }
        if FAULT != SILENT {
            replies.answer(1, text, false);
        }
        if FAULT != NEVER_ENDS {
            replies.finish(if FAULT == SAYS_NOTHING { "" } else { text });
        }
    }
}

#[derive(Default)]
struct Program(Option<String>);

impl StandIn for Program {
    fn start(_: &[String]) -> (Self, Said) {
        (Self::default(), Said::default().line("starting"))
    }

    fn read(&mut self, _: &str) -> Said {
        let used = self.0.iter().map(|tool| json!({ "tool": tool }).to_string());
        used.fold(Said::default(), Said::line)
            .line(json!({"thought": "Where was it left?"}).to_string())
            .line(json!({"answer": "By the river."}).to_string())
    }

    fn uses(&mut self, tool: &str) {
        self.0 = Some(tool.to_owned());
    }
}

type Check = fn(&str) -> Checked;

fn checks<const FAULT: u8>() -> [Check; 13] {
    [
        contract::the_manifest_declares_it::<Small<FAULT>, Program>,
        contract::every_task_gets_a_whole_answer::<Small<FAULT>, Program>,
        contract::streaming_is_what_it_says::<Small<FAULT>, Program>,
        contract::thinking_is_what_it_says::<Small<FAULT>, Program>,
        contract::nothing_follows_a_stop::<Small<FAULT>, Program>,
        contract::wordperchs_tools_are_connected::<Small<FAULT>, Program>,
        contract::a_task_can_use_wordperchs_tools::<Small<FAULT>, Program>,
        contract::any_other_tool_is_refused::<Small<FAULT>, Program>,
        contract::the_whole_conversation_reaches_the_program::<Small<FAULT>, Program>,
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
    assert_found::<THINKS_UNDECLARED>("support() says reasoning is false");
    assert_found::<HIDES_THINKING>("but the answers show otherwise");
    assert_found::<GOES_ON>("after Input::Stop it still sent");
    assert_found::<NEVER_ENDS>("never ended");
    assert_found::<USES_ANY_TOOL>("used a tool of its own");
    assert_found::<LEAVES_TOOLS_OUT>("never got the address and token");
    assert_found::<HIDES_TOOLS>("didn't say so");
    assert_found::<REFUSES_TOOLS>("a task that used search_book ended with");
    assert_found::<SHORTENS>("never sent the whole prompt");
    assert_found::<SPEAKS_FREELY>("which the manifest doesn't list");
    assert_found::<TRUSTS_THE_END>("ended without an answer");
    assert_found::<IGNORES_THE_END>("stayed open");
    assert_found::<FORGETS_THE_ACCOUNT>("didn't say who is signed in");
    assert_found::<FINISHES_WHEN_STOPPED>("a stopped task ended with");
}
