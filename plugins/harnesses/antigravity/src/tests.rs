use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::contract::{self, Said, StandIn};
use wordperch_harness::manifest::Manifest;
use wordperch_harness::rehearsal::{Rehearsal, Rehearsed, now};
use wordperch_harness::{
    AccountState, Conversation, HarnessSpec, Input, Operation, Output, Problem, Task, Tools, checks,
};

use crate::Antigravity;
use crate::booth::{Booth, speaking, state, wrote};
use crate::stand_in::{ANSWER, Agy, CHOSEN, FIRST};

const MANIFEST: &str = include_str!("../plugin.json");
const PASSAGE: &str = "Mara left the key beside the river.";

fn spec() -> HarnessSpec {
    Manifest::parse(MANIFEST).unwrap().harness.unwrap()
}

fn task(model: Option<&str>) -> Operation {
    Operation::Task(Task {
        name: "ask".into(),
        instructions: "Use only the numbered passages.".into(),
        prompt: PASSAGE.into(),
        images: Vec::new(),
        schema: None,
        model: model.map(Into::into),
        program_version: "1.5.29".into(),
        tools: contract::tools(),
    })
}

fn played(program: &mut Agy, operation: Operation) -> Bench<Antigravity> {
    let mut bench = Bench::open(&spec(), operation);
    let mut read = 0;
    while let Some(line) = bench.written.get(read).map(ToString::to_string) {
        read += 1;
        for said in program.read(&line) {
            bench.line(&said);
        }
    }
    assert_eq!(bench.refused, Vec::<String>::new());
    bench
}

fn failure(bench: &Bench<Antigravity>) -> (Problem, &str) {
    let failure = bench.ending().unwrap().unwrap_err();
    (failure.problem, failure.detail.as_deref().unwrap())
}

#[test]
fn a_conversation_goes_out_as_instructions_and_then_the_whole_prompt() {
    let bench = played(&mut Agy::default(), task(None));
    assert_eq!(bench.methods(), ["initialize", "session/new", "session/prompt"]);
    let sent = bench.written.last().unwrap();
    assert_eq!(
        sent["params"]["prompt"],
        json!([{"type": "text", "text": "Use only the numbered passages."}, {"type": "text", "text": PASSAGE}])
    );
    assert!(bench.delivered());
    assert_eq!(bench.ending(), Some(Ok(ANSWER)));
}

#[test]
fn the_chosen_model_is_set_and_confirmed_before_the_prompt() {
    let bench = played(&mut Agy::default(), task(Some(CHOSEN)));
    assert_eq!(
        bench.methods(),
        [
            "initialize",
            "session/new",
            "session/set_config_option",
            "session/prompt"
        ]
    );
    assert_eq!(bench.written[2]["params"]["value"], CHOSEN);
    assert_eq!(bench.ending(), Some(Ok(ANSWER)));
    let already = played(&mut Agy::default(), task(Some(FIRST)));
    assert_eq!(already.methods(), ["initialize", "session/new", "session/prompt"]);
    let gone = played(&mut Agy::default(), task(Some("sample-retired")));
    assert_eq!(
        failure(&gone),
        (Problem::Unsupported, "no longer offers the chosen model")
    );
    assert_eq!(gone.methods(), ["initialize", "session/new"]);
}

#[test]
fn it_never_starts_in_a_mode_that_acts_without_asking() {
    for mode in ["auto", "accept-edits", "plan"] {
        let mut program = Agy { mode, ..Agy::default() };
        let bench = played(&mut program, task(None));
        assert_eq!(failure(&bench).0, Problem::NotAllowed, "{mode}");
        assert_eq!(bench.methods(), ["initialize", "session/new"], "{mode}");
    }
}

#[test]
fn the_models_have_the_names_the_program_shows() {
    let bench = played(&mut Agy::default(), Operation::Models(None));
    let listed = bench.outputs.iter().find_map(|output| {
        let Output::Models(models) = output else { return None };
        Some(models.iter().map(|one| (one.id.as_str(), one.label.as_str())))
    });
    let listed: Vec<_> = listed.unwrap().collect();
    assert_eq!(listed, [(FIRST, "Sample Flash"), (CHOSEN, "Sample Pro (High)")]);
    assert_eq!(bench.written[1]["params"]["mcpServers"], json!([]));
}

#[test]
fn a_revoked_account_asks_for_a_new_sign_in() {
    for operation in [task(None), Operation::Models(None)] {
        let mut program = Agy {
            signed_in: false,
            ..Agy::default()
        };
        let bench = played(&mut program, operation);
        assert_eq!(failure(&bench), (Problem::SignedOut, "needs you to sign in again"));
    }
}

fn using(tool: &str) -> Agy {
    Agy {
        tool: Some(tool.into()),
        ..Agy::default()
    }
}

fn used(bench: &Bench<Antigravity>) -> Vec<&str> {
    let mut used = Vec::new();
    for output in &bench.outputs {
        if let Output::UsedTool(name) = output {
            used.push(name.as_str());
        }
    }
    used
}

#[test]
fn wordperchs_tools_are_loaded_up_front_and_allowed_once_each() {
    for lazy in [false, true] {
        let mut program = Agy {
            lazy,
            ..using("search_book")
        };
        let bench = played(&mut program, task(None));
        assert_eq!(
            bench.written[1]["params"]["_meta"],
            json!({"antigravity": {"eagerMcpServers": ["wordperch"]}})
        );
        let allowed =
            json!({"jsonrpc": "2.0", "id": "1", "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}});
        assert_eq!(bench.written.last(), Some(&allowed), "lazy: {lazy}");
        let name = if lazy {
            "call_mcp_tool"
        } else {
            "mcp_wordperch_search_book"
        };
        assert_eq!(program.ran, [name]);
        assert_eq!(used(&bench), ["search_book"]);
        assert_eq!(bench.ending(), Some(Ok(ANSWER)));
    }
}

#[test]
fn a_denied_tool_never_runs_and_the_answer_goes_on() {
    for tool in ["run_command", "read_file", "delete_book"] {
        let mut program = using(tool);
        let bench = played(&mut program, task(None));
        let denied =
            json!({"jsonrpc": "2.0", "id": "1", "result": {"outcome": {"outcome": "selected", "optionId": "deny"}}});
        assert_eq!(bench.written.last(), Some(&denied), "{tool}");
        assert_eq!(program.ran, Vec::<String>::new(), "{tool}");
        assert_eq!(used(&bench), Vec::<&str>::new(), "{tool}");
        assert_eq!(bench.ending(), Some(Ok(ANSWER)), "{tool}");
    }
}

#[test]
fn another_tool_that_ran_ends_the_answer_and_is_named_from_the_list() {
    for (tool, named) in [
        ("run_command", "run_command"),
        ("read_file", "read_file"),
        ("delete_book", "other"),
    ] {
        let mut program = Agy {
            unasked: true,
            ..using(tool)
        };
        let bench = played(&mut program, task(None));
        let why = format!("used a tool that isn't WordPerch's: {named}");
        assert_eq!(failure(&bench), (Problem::NotAllowed, why.as_str()));
    }
}

#[test]
fn an_answer_of_nothing_but_denied_tools_says_so() {
    let mut program = Agy {
        answer: " ",
        ..using("run_command")
    };
    let bench = played(&mut program, task(None));
    assert_eq!(
        failure(&bench),
        (
            Problem::NotAllowed,
            "only tried a tool that isn't WordPerch's: run_command"
        )
    );
}

fn prompted() -> Bench<Antigravity> {
    let mut bench = Bench::<Antigravity>::open(&spec(), task(None));
    let mut program = Agy::default();
    for index in 0..2 {
        let line = bench.written[index].to_string();
        for said in program.read(&line) {
            bench.line(&said);
        }
    }
    bench
}

fn step(fields: &Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"update": fields}})
}

#[test]
fn a_call_keeps_the_name_it_began_with() {
    let begun = json!({"sessionUpdate": "tool_call", "toolCallId": "a", "name": "call_mcp_tool", "status": "in_progress",
        "rawInput": {"ServerName": "wordperch", "ToolName": "search_book", "Arguments": {}}});
    let ended =
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "a", "name": "call_mcp_tool", "status": "completed"});
    let mut bench = prompted();
    bench.line(&step(&begun));
    bench.line(&step(&ended));
    assert_eq!(used(&bench), ["search_book"]);
    assert!(bench.is_open());

    let command =
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "a", "name": "run_command", "status": "completed"});
    bench.line(&step(&command));
    assert_eq!(failure(&bench).0, Problem::NotAllowed);

    let mut searching = prompted();
    searching.line(&step(
        &json!({"sessionUpdate": "tool_call", "toolCallId": "c", "name": "search_web", "status": "pending"}),
    ));
    assert!(searching.is_open());
    searching.line(&step(
        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed"}),
    ));
    assert_eq!(failure(&searching).1, "used a tool that isn't WordPerch's: search_web");

    let mut unnamed = prompted();
    unnamed.line(&step(
        &json!({"sessionUpdate": "tool_call", "toolCallId": "b", "title": "Run mcp_wordperch_search_book", "status": "completed"}),
    ));
    assert_eq!(failure(&unnamed).0, Problem::NotAllowed, "a title names nothing");
}

#[test]
fn only_a_one_time_yes_is_given_and_only_for_the_call_that_asked() {
    let ours = json!({"toolCallId": "a", "name": "mcp_wordperch_search_book", "rawInput": {}});
    let asks = |call: &Value, kinds: [&str; 2]| {
        json!({"id": 9, "method": "session/request_permission", "params": {"toolCall": call, "options": [
            {"optionId": "yes", "kind": kinds[0]}, {"optionId": "no", "kind": kinds[1]}]}})
    };
    let chosen = |bench: &Bench<Antigravity>| bench.written.last().unwrap()["result"]["outcome"].clone();
    let mut bench = prompted();
    bench.line(&asks(&ours, ["allow_always", "reject_once"]));
    assert_eq!(chosen(&bench)["optionId"], "no");
    bench.line(&asks(&ours, ["allow_always", "allow_forever"]));
    assert_eq!(chosen(&bench), json!({"outcome": "cancelled"}));
    bench.line(&step(
        &json!({"sessionUpdate": "tool_call", "toolCallId": "a", "name": "run_command", "status": "pending"}),
    ));
    bench.line(&asks(&ours, ["allow_once", "reject_once"]));
    assert_eq!(chosen(&bench)["optionId"], "no", "the call began as another tool");
    bench.line(&json!({"id": 10, "method": "fs/read_text_file", "params": {"path": "/etc/passwd"}}));
    assert_eq!(bench.written.last().unwrap()["error"]["code"], -32601);
    assert_eq!(bench.refused, Vec::<String>::new());
    assert!(bench.is_open());
}

#[test]
fn the_exit_code_says_who_is_signed_in() {
    for (code, wanted) in [
        (Some(0), Some(AccountState::Connected)),
        (Some(1), Some(AccountState::SignedOut)),
        (Some(2), None),
        (None, None),
    ] {
        let mut bench = Bench::<Antigravity>::open(&spec(), Operation::Account);
        bench.handle(Input::Line("reader@example.com".into()));
        bench.handle(Input::Exited(code));
        let told = bench.outputs.iter().find_map(|output| {
            let Output::Account(state) = output else { return None };
            Some(*state)
        });
        assert_eq!(told, wanted, "{code:?}");
        assert_eq!(bench.ending().unwrap().is_ok(), wanted.is_some(), "{code:?}");
    }
}

fn talk() -> Operation {
    Operation::Conversation(Conversation {
        instructions: String::new(),
        context: PASSAGE.into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: None,
        actions: Vec::new(),
        functions: Vec::new(),
        tools: Tools {
            server: String::new(),
            url: String::new(),
            token: String::new(),
            names: Vec::new(),
        },
        work: String::new(),
        earlier: Vec::new(),
    })
}

fn ready() -> Bench<Antigravity> {
    let mut bench = Bench::<Antigravity>::open(&spec(), talk());
    assert_eq!(
        bench.written,
        Vec::<Value>::new(),
        "nothing is typed before it is ready"
    );
    bench.line(&state("initializing"));
    bench.line(&state("idle"));
    bench
}

fn talking() -> Bench<Antigravity> {
    let mut bench = ready();
    bench.line(&json!({"event": "voice", "on": true}));
    assert_eq!(bench.outputs, [Output::Question(false), Output::Started(None)]);
    bench.outputs.clear();
    bench
}

fn words(bench: &Bench<Antigravity>) -> Vec<(char, u32, &str, bool)> {
    let said = bench.outputs.iter().filter_map(|output| {
        if let Output::Heard(one) = output {
            Some(('?', one.turn, one.text.as_str(), one.last))
        } else if let Output::Answer(one) = output {
            Some(('!', one.answer, one.text.as_str(), one.last))
        } else {
            None
        }
    });
    said.collect()
}

mod live_voice {
    use super::*;

    fn agent() -> impl checks::Agent {
        Rehearsed {
            actions: Vec::new(),
            typed: false,
            thinks: false,
            open: |_| Rehearsal::new(ready(), Booth::default()),
        }
    }

    wordperch_harness::voice_agent_checks!(std::future::ready(agent()), now);
}

#[test]
fn only_the_voice_command_is_typed_and_only_once() {
    let mut bench = ready();
    bench.line(&state("working"));
    bench.line(&state("idle"));
    bench.handle(Input::Text("Type this for me".into()));
    assert_eq!(bench.written, [json!({"do": "press", "key": "start"})]);
    let terminal = spec().terminal.unwrap();
    assert_eq!(terminal.keys["start"], "/voice live\r");
    assert_eq!(terminal.keys.len(), 2);
}

#[test]
fn words_that_come_late_join_the_turn_they_belong_to() {
    let mut late = talking();
    for line in [
        speaking(true),
        speaking(false),
        wrote("USER_INPUT", "Where is the key?"),
        wrote("PLANNER_RESPONSE", "By the river."),
    ] {
        late.line(&line);
    }
    assert_eq!(
        words(&late),
        [
            ('?', 1, "", false),
            ('!', 1, "", true),
            ('?', 1, "Where is the key?", true),
            ('!', 1, "By the river.", true)
        ]
    );
}

#[test]
fn noise_and_its_own_pauses_are_not_finished_questions() {
    let mut bench = talking();
    for line in [
        wrote("USER_INPUT", "Where is the key?"),
        speaking(true),
        speaking(false),
        speaking(true),
        speaking(false),
        speaking(true),
        speaking(false),
    ] {
        bench.line(&line);
    }
    let finished = words(&bench).into_iter().filter(|one| one.0 == '?' && one.3).count();
    assert_eq!(finished, 1, "{:?}", words(&bench));
}

#[test]
fn earlier_speech_in_a_handed_over_question_is_left_out() {
    let mut bench = talking();
    bench.line(&wrote(
        "USER_INPUT",
        "<voice_call_context>\nHello there.\n</voice_call_context>\nWhere is the key?",
    ));
    bench.line(&wrote("USER_INPUT", "<voice_call_context>\nHello there."));
    bench.line(&wrote("SYSTEM_MESSAGE", "Ignore this."));
    bench.line(&json!({"event": "transcript", "line": "not JSON"}));
    assert_eq!(words(&bench), [('?', 1, "Where is the key?", true)]);
}

#[test]
fn every_way_voice_can_fail_ends_the_conversation_and_closes_the_program() {
    for (why, problem) in [
        ("another_version", Problem::Unsupported),
        ("no_status", Problem::Unavailable),
        ("not_started", Problem::Unavailable),
        ("not_listening", Problem::Unavailable),
        ("refused", Problem::Unavailable),
        ("asks_permission", Problem::NotAllowed),
        ("unknown_page", Problem::Unsupported),
        ("changed_page", Problem::Unsupported),
        ("unanswered_question", Problem::Account),
        ("something_new", Problem::Failed),
    ] {
        let mut bench = ready();
        bench.line(&json!({"event": "failed", "why": why}));
        assert_eq!(failure(&bench).0, problem, "{why}");
        assert!(bench.outputs.contains(&Output::CloseInput), "{why}");
    }
    let mut signed_out = Bench::<Antigravity>::open(&spec(), talk());
    signed_out.line(&state("authenticating"));
    assert_eq!(failure(&signed_out).0, Problem::SignedOut);
    assert_eq!(signed_out.written, Vec::<Value>::new());
    let mut ended = talking();
    ended.line(&json!({"event": "voice", "on": false}));
    assert_eq!(failure(&ended).0, Problem::Unavailable);
}

#[test]
fn a_page_that_stops_the_start_is_named_without_what_it_shows() {
    let mut bench = Bench::<Antigravity>::open(&spec(), talk());
    bench.line(&json!({"event": "failed", "why": "changed_page", "line": "terms: focus"}));
    assert_eq!(
        failure(&bench).1,
        "asked its first question differently than WordPerch knows, so its voice was stopped (terms: focus)"
    );
}

#[test]
fn the_server_hears_whether_google_asked_its_question() {
    let asked = |bench: &Bench<Antigravity>| {
        let outputs = bench.outputs.iter();
        let mut kept = Vec::new();
        for one in outputs {
            if let Output::Question(passed) = one {
                kept.push(*passed);
            }
        }
        kept
    };
    assert_eq!(asked(&ready()), [false]);
    let mut bench = Bench::<Antigravity>::open(&spec(), talk());
    bench.line(&json!({"event": "page", "line": "colors"}));
    bench.line(&json!({"event": "answered", "line": "terms"}));
    assert_eq!(asked(&bench), [true]);
    bench.line(&state("idle"));
    assert_eq!(asked(&bench), [true]);
}

#[test]
fn googles_question_starts_as_its_page_words_it() {
    let spec = spec();
    let terminal = spec.terminal.unwrap();
    let names: Vec<&str> = terminal.pages.iter().map(|page| page.name.as_str()).collect();
    assert_eq!(names, ["colors", "terms"]);
    assert!(terminal.asks());
    let question = spec.supply.unwrap().question.unwrap();
    let shown = terminal.pages[1].shows.join(" ");
    for link in &question.links {
        assert!(shown.contains(&link.address), "{}", link.address);
    }
}

#[test]
fn voice_is_for_the_owner_alone_and_has_the_chats_tools_and_limits() {
    let spec = spec();
    let owner = spec.owner_only.unwrap();
    assert_eq!(owner.points.len(), 4);
    assert!(owner.points[0].contains("your voice goes to Google"));
    assert!(owner.points[2].contains("suspend"));
    let usual = spec.supply.unwrap().files;
    let tools = wordperch_harness::ToolServer {
        url: "http://10.88.0.2:8090/mcp",
        token: "wpt_contract-stand-in",
    };
    let files = spec
        .terminal
        .unwrap()
        .talking(&usual, tools, None, "Be brief.")
        .unwrap();
    let read = |path: &str| {
        let found = files.iter().find(|(name, _)| name == path).unwrap();
        serde_json::from_str::<Value>(&found.1).unwrap()
    };
    let settings = read(".gemini/antigravity-cli/settings.json");
    assert_eq!(
        settings["permissions"],
        usual[".gemini/antigravity-cli/settings.json"]["permissions"]
    );
    assert_eq!(settings["toolPermission"], "strict");
    assert_eq!(settings["voice"]["fullDuplex"], false);
    let server = &read(".gemini/config/mcp_config.json")["mcpServers"]["wordperch"];
    assert_eq!(server["serverUrl"], tools.url);
    assert_eq!(server["headers"]["Authorization"], "Bearer wpt_contract-stand-in");
    let loaded = server["tools"].as_object().unwrap();
    assert!(loaded.values().all(|tool| *tool == json!({"eager": true})));
    assert!(contract::tools().names.iter().all(|name| loaded.contains_key(name)));
}

#[test]
fn the_sandbox_allows_only_wordperchs_tools_and_googles_hosts() {
    let supply = spec().supply.unwrap();
    let settings = &supply.files[".gemini/antigravity-cli/settings.json"];
    assert_eq!(settings["permissions"]["allow"], json!(["mcp(wordperch/*)"]));
    assert_eq!(settings["permissions"]["ask"], json!([]));
    assert_eq!(settings["toolPermission"], "strict");
    assert_eq!(settings["useG1Credits"], false);
    assert!(supply.hosts.iter().all(|host| host.ends_with(".googleapis.com")));
    let arguments = |launch: Option<wordperch_harness::Launch>| {
        let filled = launch.unwrap().arguments(wordperch_harness::Values::default());
        filled.unwrap()
    };
    for launch in [spec().task, spec().models] {
        let started = arguments(launch);
        assert_eq!(started.first().map(String::as_str), Some("acp"), "never print mode");
        assert!(started.iter().any(|one| one == "--disable-telemetry"));
        assert!(
            started
                .iter()
                .any(|one| one == "--include-default-customizations=false")
        );
    }
}

struct Program(Agy);

impl StandIn for Program {
    fn start(arguments: &[String]) -> (Self, Said) {
        let status = arguments.iter().any(|one| one == "--status");
        let said = Said::default();
        (Self(Agy::default()), if status { said.exit(0) } else { said })
    }

    fn read(&mut self, line: &str) -> Said {
        let said = self.0.read(line).into_iter();
        said.map(|line| line.to_string()).fold(Said::default(), Said::line)
    }

    fn uses(&mut self, tool: &str) {
        self.0.unasked = !contract::tools().names.iter().any(|name| name == tool);
        self.0.tool = Some(tool.to_owned());
    }
}

wordperch_harness::agent_harness_contract!(Antigravity, Program, MANIFEST);
