#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

use serde_json::{Value, json};
use wordperch_harness::acp::Acp;
use wordperch_harness::bench::Bench;
use wordperch_harness::contract::{self, Said, StandIn};
use wordperch_harness::manifest::Manifest;
use wordperch_harness::{HarnessSpec, Input, Operation, Output, Problem, Task};

const PROMPT: &str = "Explain why Mara left the key.";
const MODEL: &str = "wordperch/synthetic/small";

fn spec() -> HarnessSpec {
    let manifest = Manifest::parse(include_str!("../../../contract-fixtures/wordperch-opencode.json")).unwrap();
    let spec = manifest.harness.unwrap();
    assert_eq!(spec.problems(), Vec::<String>::new());
    spec
}

fn asked(model: Option<&str>) -> Bench<Acp> {
    let task = Task {
        name: "explain".into(),
        instructions: String::new(),
        prompt: PROMPT.into(),
        images: Vec::new(),
        schema: None,
        model: model.map(str::to_owned),
        program_version: "2.5.1".into(),
        tools: contract::tools(),
    };
    Bench::open(&spec(), Operation::Task(task))
}

fn session(models: &[&str]) -> Value {
    let options: Vec<Value> = models.iter().map(|model| json!({"value": model})).collect();
    json!({"id": 1, "result": {"sessionId": "s1", "configOptions": [
        {"id": "model", "category": "model", "currentValue": models.first(), "options": options}]}})
}

fn prompted() -> Bench<Acp> {
    let mut bench = asked(Some(MODEL));
    bench.line(&json!({"id": 0, "result": {"protocolVersion": 1}}));
    bench.line(&session(&[MODEL]));
    assert_eq!(bench.methods(), ["initialize", "session/new", "session/prompt"]);
    bench
}

fn update(update: &Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

fn chunk(text: &str) -> Value {
    update(&json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}))
}

fn failed(bench: &Bench<Acp>) -> (Problem, &str) {
    assert_eq!(bench.refused, Vec::<String>::new());
    let failure = bench.ending().unwrap().unwrap_err();
    (failure.problem, failure.detail.as_deref().unwrap())
}

#[test]
fn an_answer_arrives_in_pieces_and_ends_whole() {
    let mut bench = prompted();
    assert_eq!(bench.written[2]["params"]["prompt"][0]["text"], PROMPT);
    bench.line(&chunk("Mara wanted "));
    bench.line(&update(
        &json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "The river."}}),
    ));
    bench.line(&chunk("Jory to find it."));
    bench.line(&json!({"id": 2, "result": {"stopReason": "end_turn"}}));
    assert_eq!(bench.ending().unwrap(), Ok("Mara wanted Jory to find it."));
    let pieces = bench
        .outputs
        .iter()
        .filter(|output| matches!(output, Output::Answer(_)));
    assert_eq!(pieces.count(), 2);
    assert!(!bench.is_open());
    assert_eq!(bench.refused, Vec::<String>::new());
}

#[test]
fn another_model_stops_before_the_prompt() {
    for models in [vec![MODEL, "wordperch/other"], vec!["wordperch/other"]] {
        let mut bench = asked(Some(MODEL));
        bench.line(&json!({"id": 0, "result": {}}));
        bench.line(&session(&models));
        assert_eq!(failed(&bench).0, Problem::NotAllowed);
        assert_eq!(bench.methods(), ["initialize", "session/new"]);
    }
    let mut bench = prompted();
    bench.line(&update(
        &json!({"sessionUpdate": "config_option_update", "configOptions": [
        {"id": "model", "currentValue": "wordperch/other"}]}),
    ));
    assert_eq!(failed(&bench), (Problem::NotAllowed, "switched models"));
}

#[test]
fn any_program_works_without_a_chosen_model() {
    let mut bench = asked(None);
    bench.line(&json!({"id": "0", "result": {}}));
    bench.line(&json!({"id": "1", "result": {"sessionId": "s1"}}));
    assert_eq!(bench.methods().last(), Some(&"session/prompt"));
}

#[test]
fn tools_and_files_are_refused() {
    let mut bench = prompted();
    let call = |title: &str| update(&json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": title}));
    bench.line(&call("bash"));
    assert_eq!(
        failed(&bench),
        (Problem::NotAllowed, "used a tool that isn't WordPerch's")
    );

    let mut bench = prompted();
    bench.line(&call("wordperch_search_book"));
    bench.line(&update(
        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}),
    ));
    assert!(bench.outputs.contains(&Output::UsedTool("search_book".into())));
    assert!(bench.is_open());

    let mut bench = prompted();
    bench.line(
        &json!({"id": 7, "method": "session/request_permission", "params": {"options": [
        {"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}}),
    );
    assert_eq!(
        failed(&bench),
        (
            Problem::NotAllowed,
            "asked for a tool or a file: session/request_permission"
        )
    );
    let refusal = json!({"jsonrpc": "2.0", "id": 7, "result": {"outcome": {"outcome": "selected", "optionId": "no"}}});
    assert_eq!(bench.written.last(), Some(&refusal));

    let mut bench = prompted();
    bench.line(&json!({"id": 8, "method": "fs/read_text_file", "params": {"path": "/etc/passwd"}}));
    assert_eq!(
        failed(&bench),
        (Problem::NotAllowed, "asked for a tool or a file: fs/read_text_file")
    );
    assert_eq!(bench.written.last().unwrap()["error"]["code"], -32601);
}

#[test]
fn a_program_that_errs_or_ends_early_fails_plainly() {
    let mut bench = asked(None);
    bench.line(&json!({"id": 0, "error": {"code": 1, "message": "for ada@example.org"}}));
    assert_eq!(failed(&bench), (Problem::Failed, "refused initialize"));
    let mut bench = prompted();
    bench.handle(Input::Exited(Some(1)));
    assert_eq!(failed(&bench), (Problem::Failed, "ended during session/prompt"));
    let mut bench = prompted();
    bench.line(&json!({"id": 2, "result": {"stopReason": "max_tokens"}}));
    assert_eq!(failed(&bench), (Problem::Failed, "didn't end its answer normally"));
}

#[test]
fn stopping_asks_the_program_to_stop_first() {
    let mut bench = prompted();
    bench.handle(Input::Stop);
    assert_eq!(bench.methods().last(), Some(&"session/cancel"));
    assert!(bench.is_open());
    bench.line(&json!({"id": 2, "result": {"stopReason": "cancelled"}}));
    assert_eq!(failed(&bench), (Problem::Cancelled, "was stopped"));
}

fn used(tool: &str) -> Value {
    let title = if tool == "search_book" {
        "wordperch_search_book"
    } else {
        tool
    };
    update(&json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": title}))
}

#[derive(Default)]
struct Program(Option<String>);

impl StandIn for Program {
    fn start(_: &[String]) -> (Self, Said) {
        (Self::default(), Said::default())
    }

    fn read(&mut self, line: &str) -> Said {
        let asked: Value = serde_json::from_str(line).unwrap();
        let field = |name: &str| asked.get(name).cloned().unwrap_or_default();
        let id = field("id");
        let events = match field("method").as_str() {
            Some("initialize") => vec![json!({"id": id, "result": {"protocolVersion": 1}})],
            Some("session/new") => vec![json!({"id": id, "result": {"sessionId": "s1"}})],
            Some("session/prompt") => {
                let thought =
                    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "A river."}});
                let answer = [
                    update(&thought),
                    chunk("By the river."),
                    json!({"id": id, "result": {"stopReason": "end_turn"}}),
                ];
                self.0.iter().map(|tool| used(tool)).chain(answer).collect()
            }
            _ => Vec::new(),
        };
        events.iter().map(ToString::to_string).fold(Said::default(), Said::line)
    }

    fn uses(&mut self, tool: &str) {
        self.0 = Some(tool.to_owned());
    }
}

wordperch_harness::agent_harness_contract!(
    Acp,
    Program,
    include_str!("../../../contract-fixtures/wordperch-opencode.json")
);
