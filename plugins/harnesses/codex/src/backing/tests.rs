use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::{
    AgentWork, Conversation, EarlierMessage, Input, Operation, Outcome, Output, Piece, Problem, Speaker, Tools, Usage,
    WorkState,
};

use crate::Codex;
use crate::tests::spec;

fn asked() -> Conversation {
    Conversation {
        instructions: "You are the voice of WordPerch.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: Some("gpt-first".into()),
        voice: None,
        offer: None,
        actions: Vec::new(),
        functions: Vec::new(),
        tools: Tools {
            server: "wordperch".into(),
            url: "http://10.88.0.2:8090/mcp".into(),
            token: "wpt_one".into(),
            names: vec!["read_passage".into(), "show".into()],
        },
        work: "Use WordPerch's tools.".into(),
        earlier: vec![
            EarlierMessage {
                speaker: Speaker::Reader,
                text: "Who is Jory?".into(),
            },
            EarlierMessage {
                speaker: Speaker::Agent,
                text: "The keeper.".into(),
            },
        ],
    }
}

fn opened(asked: Conversation) -> Bench<Codex> {
    let mut bench = Bench::<Codex>::open(&spec(), Operation::Conversation(asked));
    for (id, result) in [
        (1, json!({})),
        (2, json!({"account": {"type": "chatgpt"}})),
        (3, json!({"thread": {"id": "t1"}})),
        (4, json!({})),
        (5, json!({})),
    ] {
        bench.line(&json!({"id": id, "result": result}));
    }
    tell(&mut bench, "thread/realtime/started", json!({}));
    assert_eq!(bench.outputs, [Output::Started(None)]);
    assert_eq!(bench.refused, Vec::<String>::new());
    bench.outputs.clear();
    bench
}

fn tell(bench: &mut Bench<Codex>, method: &str, mut params: Value) {
    params["threadId"] = json!("t1");
    bench.line(&json!({"method": method, "params": params}));
}

fn asks(bench: &mut Bench<Codex>, words: &str) {
    tell(
        bench,
        "thread/realtime/transcript/done",
        json!({"role": "user", "text": words}),
    );
}

fn turn(bench: &mut Bench<Codex>, event: &str, id: &str, status: &str) {
    tell(
        bench,
        &format!("turn/{event}"),
        json!({"turn": {"id": id, "status": status}}),
    );
}

fn tool(bench: &mut Bench<Codex>, event: &str, server: &str, name: &str) {
    let item = json!({"type": "mcpToolCall", "id": "call-1", "server": server, "tool": name});
    tell(
        bench,
        &format!("item/{event}"),
        json!({"turnId": "turn-1", "item": item}),
    );
}

fn spent(bench: &mut Bench<Codex>, input: u64, output: u64) {
    let total = json!({"inputTokens": input, "outputTokens": output});
    tell(
        bench,
        "thread/tokenUsage/updated",
        json!({"turnId": "turn-1", "tokenUsage": {"total": total}}),
    );
}

fn work(id: &str, state: WorkState) -> Output {
    Output::Work(AgentWork { id: id.into(), state })
}

fn usage(input: u64, output: u64) -> Output {
    Output::Usage(Usage {
        model: None,
        input_units: Some(input),
        output_units: Some(output),
    })
}

fn sent(bench: &Bench<Codex>, method: &str) -> Vec<Value> {
    let named = bench.written.iter().filter(|line| line["method"] == method);
    named.map(|line| line["params"].clone()).collect()
}

#[test]
fn a_long_brief_in_any_script_never_goes_where_the_program_limits_its_length() {
    let brief = "\u{65e5}".repeat(20_000);
    let mut talk = asked();
    talk.work.clone_from(&brief);
    let bench = opened(talk);
    assert_eq!(sent(&bench, "thread/start")[0]["baseInstructions"], brief.as_str());
    let start = sent(&bench, "thread/realtime/start")[0].to_string();
    assert!(!start.contains('\u{65e5}'));
    assert!(start.len() < 8_192);
}

#[test]
fn the_voice_opens_on_the_chats_own_agent_and_its_past() {
    let bench = opened(asked());
    let thread = &sent(&bench, "thread/start")[0];
    assert_eq!(thread["model"], "gpt-first");
    assert_eq!(thread["baseInstructions"], "Use WordPerch's tools.");
    let start = &sent(&bench, "thread/realtime/start")[0];
    assert_eq!(start["clientManagedHandoffs"], false);
    assert_eq!(start["codexResponseHandoffMode"], "commentary");
    assert_eq!(start["delegationAckFiller"], true);
    assert_eq!(start["realtimeStartInstructions"], super::LIVE);
    let past = &sent(&bench, "thread/inject_items")[0]["items"];
    let roles: Vec<&str> = past
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["role"].as_str())
        .collect();
    assert_eq!(roles, ["developer", "user", "assistant", "developer"]);
    assert_eq!(past[1]["content"][0]["text"], "Who is Jory?");
    assert_eq!(past[2]["content"][0]["type"], "output_text");
    let order = bench.methods();
    let at = |name: &str| order.iter().position(|method| *method == name).unwrap();
    assert!(at("thread/inject_items") < at("thread/realtime/start"));
}

#[test]
fn a_handed_off_turn_is_followed_with_its_tools_and_what_it_cost() {
    let mut bench = opened(asked());
    asks(&mut bench, "What does he hold?");
    bench.outputs.clear();
    turn(&mut bench, "started", "turn-1", "inProgress");
    tool(&mut bench, "started", "wordperch", "read_passage");
    tool(&mut bench, "completed", "wordperch", "read_passage");
    spent(&mut bench, 900, 40);
    turn(&mut bench, "completed", "turn-1", "completed");
    turn(&mut bench, "started", "turn-2", "inProgress");
    spent(&mut bench, 1_500, 70);
    turn(&mut bench, "completed", "turn-2", "failed");
    assert_eq!(
        bench.outputs,
        [
            work("turn-1", WorkState::Started),
            Output::UsedTool("read_passage".into()),
            usage(900, 40),
            work("turn-1", WorkState::Finished),
            work("turn-2", WorkState::Started),
            usage(600, 30),
            work("turn-2", WorkState::Failed),
        ]
    );
    assert_eq!(sent(&bench, "turn/interrupt"), Vec::<Value>::new());
}

#[test]
fn stopping_ends_the_turn_behind_the_voice_and_the_call_goes_on() {
    let mut bench = opened(asked());
    asks(&mut bench, "What does he hold?");
    turn(&mut bench, "started", "turn-1", "inProgress");
    bench.outputs.clear();
    bench.handle(Input::Interrupt);
    assert_eq!(
        sent(&bench, "turn/interrupt"),
        [json!({"threadId": "t1", "turnId": "turn-1"})]
    );
    let asked = bench.written.last().unwrap()["id"].clone();
    bench.line(&json!({"id": asked, "error": {"code": -32600, "message": "no active turn"}}));
    spent(&mut bench, 300, 9);
    turn(&mut bench, "completed", "turn-1", "completed");
    assert_eq!(
        bench.outputs,
        [work("turn-1", WorkState::Stopped), usage(300, 9)],
        "it finished as the reader stopped it, and still counts"
    );
    bench.handle(Input::Interrupt);
    assert_eq!(sent(&bench, "turn/interrupt").len(), 1, "nothing left to stop");
}

#[test]
fn a_turn_that_starts_after_the_stop_is_ended_and_never_told() {
    let mut bench = opened(asked());
    asks(&mut bench, "What does he hold?");
    bench.handle(Input::Interrupt);
    bench.outputs.clear();
    turn(&mut bench, "started", "turn-1", "inProgress");
    assert_eq!(sent(&bench, "turn/interrupt").len(), 1);
    turn(&mut bench, "completed", "turn-1", "interrupted");
    assert_eq!(bench.outputs, []);
    asks(&mut bench, "Then who is Mara?");
    turn(&mut bench, "started", "turn-2", "inProgress");
    assert_eq!(bench.outputs.last(), Some(&work("turn-2", WorkState::Started)));
}

#[test]
fn a_tool_that_isnt_wordperchs_ends_the_conversation() {
    for (server, name) in [("wordperch", "delete_library"), ("elsewhere", "show")] {
        let mut bench = opened(asked());
        turn(&mut bench, "started", "turn-1", "inProgress");
        tool(&mut bench, "started", server, name);
        assert!(
            matches!(bench.outputs.last(), Some(Output::Ended(Outcome::Failed(failure))) if failure.problem == Problem::NotAllowed)
        );
    }
}

#[test]
fn anything_codex_does_by_itself_ends_the_conversation_and_names_only_its_form() {
    for kind in [
        "commandExecution",
        "fileChange",
        "imageView",
        "webSearch",
        "dynamicToolCall",
        "toolCall",
        "subAgentActivity",
    ] {
        let mut bench = opened(asked());
        turn(&mut bench, "started", "turn-1", "inProgress");
        let item = json!({"type": kind, "id": "c", "tool": "exec", "command": "cat letter.txt"});
        tell(&mut bench, "item/started", json!({"turnId": "turn-1", "item": item}));
        let Some(Output::Ended(Outcome::Failed(failure))) = bench.outputs.last() else {
            panic!("{kind} went on");
        };
        let why = format!("used something other than WordPerch's tools: {kind}");
        assert_eq!(
            (failure.problem, failure.detail.as_ref()),
            (Problem::NotAllowed, Some(&why))
        );
    }
}

#[test]
fn the_past_is_told_again_once_codex_has_shortened_its_memory() {
    let mut bench = opened(asked());
    turn(&mut bench, "started", "turn-1", "inProgress");
    let item = json!({"type": "contextCompaction", "id": "c"});
    tell(&mut bench, "item/completed", json!({"turnId": "turn-1", "item": item}));
    assert_eq!(sent(&bench, "thread/inject_items").len(), 1);
    turn(&mut bench, "completed", "turn-1", "completed");
    assert_eq!(sent(&bench, "thread/inject_items").len(), 2);
    assert_eq!(bench.refused, Vec::<String>::new());
}

#[test]
fn talking_over_the_work_ends_it_and_the_next_words_start_their_own() {
    let mut bench = opened(asked());
    asks(&mut bench, "What does he hold?");
    turn(&mut bench, "started", "turn-1", "inProgress");
    bench.outputs.clear();
    tell(
        &mut bench,
        "thread/realtime/transcript/delta",
        json!({"role": "user", "delta": "No, tell"}),
    );
    assert_eq!(bench.outputs.first(), Some(&work("turn-1", WorkState::Stopped)));
    asks(&mut bench, "No, tell me about Mara.");
    assert_eq!(sent(&bench, "turn/interrupt").len(), 1);
    turn(&mut bench, "completed", "turn-1", "interrupted");
    turn(&mut bench, "started", "turn-2", "inProgress");
    assert_eq!(bench.outputs.last(), Some(&work("turn-2", WorkState::Started)));
    bench.handle(Input::Text("And Jory?".into()));
    assert_eq!(sent(&bench, "turn/interrupt").len(), 2, "typing over it does the same");
}

#[test]
fn a_noise_without_words_leaves_the_agent_at_its_work() {
    let mut bench = opened(asked());
    asks(&mut bench, "Who is Mara?");
    turn(&mut bench, "started", "turn-1", "inProgress");
    asks(&mut bench, " ");
    assert_eq!(sent(&bench, "turn/interrupt"), Vec::<Value>::new());
    asks(&mut bench, "And who is Jory?");
    assert_eq!(sent(&bench, "turn/interrupt").len(), 1);
}

#[test]
fn words_written_down_after_their_own_turn_began_do_not_end_it() {
    let mut bench = opened(asked());
    turn(&mut bench, "started", "turn-1", "inProgress");
    asks(&mut bench, "What does he hold?");
    assert_eq!(sent(&bench, "turn/interrupt"), Vec::<Value>::new());
    asks(&mut bench, "Never mind.");
    assert_eq!(sent(&bench, "turn/interrupt").len(), 1);
}

#[test]
fn what_the_reader_did_is_told_to_the_agent_behind_without_a_turn() {
    let mut bench = opened(asked());
    bench.handle(Input::Noticed("The reader set new lamps to 5.".into()));
    let told = &sent(&bench, "thread/inject_items")[1]["items"];
    assert_eq!(told[0]["role"], "developer");
    assert!(
        told[0]["content"][0]["text"]
            .as_str()
            .unwrap()
            .ends_with("The reader set new lamps to 5.")
    );
    assert_eq!(sent(&bench, "thread/realtime/appendText"), Vec::<Value>::new());
    assert_eq!(bench.refused, Vec::<String>::new());
}

fn thinks(bench: &mut Bench<Codex>, turn: &str, words: &str) {
    let delta = json!({"turnId": turn, "itemId": "r1", "delta": words, "summaryIndex": 0});
    tell(bench, "item/reasoning/summaryTextDelta", delta);
}

fn thought(text: &str, last: bool) -> Output {
    Output::Reasoning(Piece {
        text: text.into(),
        last,
    })
}

#[test]
fn the_summary_of_its_thinking_arrives_in_pieces_and_the_raw_thinking_never() {
    let mut bench = opened(asked());
    let part = |index: u32| json!({"turnId": "w1", "itemId": "r1", "summaryIndex": index});
    turn(&mut bench, "started", "w1", "inProgress");
    tell(&mut bench, "item/reasoning/summaryPartAdded", part(0));
    thinks(&mut bench, "w1", "Looking for ");
    thinks(&mut bench, "w1", "the key.");
    tell(&mut bench, "item/reasoning/summaryPartAdded", part(1));
    thinks(&mut bench, "w1", "Reading on.");
    let raw = json!({"turnId": "w1", "itemId": "r1", "delta": "secret", "contentIndex": 0});
    tell(&mut bench, "item/reasoning/textDelta", raw);
    let done = json!({"turnId": "w1", "item": {"id": "r1", "type": "reasoning", "summary": ["Looking for the key."]}});
    tell(&mut bench, "item/completed", done);
    assert_eq!(
        bench.outputs,
        [
            work("w1", WorkState::Started),
            thought("Looking for ", false),
            thought("the key.", false),
            thought("", true),
            thought("Reading on.", false),
            thought("", true),
        ]
    );
}

#[test]
fn thinking_ends_with_the_turn_the_reader_stopped() {
    let mut bench = opened(asked());
    asks(&mut bench, "Who has the key?");
    turn(&mut bench, "started", "w1", "inProgress");
    thinks(&mut bench, "w1", "Looking.");
    bench.handle(Input::Interrupt);
    bench.outputs.clear();
    thinks(&mut bench, "w1", "Still looking.");
    asks(&mut bench, "And who is Mara?");
    turn(&mut bench, "started", "w2", "inProgress");
    thinks(&mut bench, "w1", "Late.");
    thinks(&mut bench, "w2", "Someone new.");
    let thoughts = bench
        .outputs
        .iter()
        .filter(|output| matches!(output, Output::Reasoning(_)));
    assert_eq!(thoughts.collect::<Vec<_>>(), [&thought("Someone new.", false)]);
}
