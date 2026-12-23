use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::contract::{self, Said, StandIn};
use wordperch_harness::manifest::Manifest;
use wordperch_harness::{AccountState, Conversation, HarnessSpec, Input, Operation, Output, Problem, Task};

use crate::Antigravity;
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

#[test]
fn a_permission_request_is_refused_and_ends_the_task() {
    let mut bench = Bench::<Antigravity>::open(&spec(), task(None));
    let mut program = Agy::default();
    for index in 0..2 {
        let line = bench.written[index].to_string();
        for said in program.read(&line) {
            bench.line(&said);
        }
    }
    bench.line(
        &json!({"id": 9, "method": "session/request_permission", "params": {"options": [
        {"optionId": "always", "kind": "allow_always"}, {"optionId": "no", "kind": "reject_once"}]}}),
    );
    assert_eq!(failure(&bench).0, Problem::NotAllowed);
    assert_eq!(bench.written.last().unwrap()["result"]["outcome"]["optionId"], "no");
}

#[test]
fn the_programs_own_way_to_reach_a_lazy_tool_is_refused() {
    for tool in ["run_command", "../call_mcp_tool", "search_book_and_more"] {
        let mut program = Agy {
            tool: Some(tool.into()),
            ..Agy::default()
        };
        let bench = played(&mut program, task(None));
        assert_eq!(failure(&bench).0, Problem::NotAllowed, "{tool}");
    }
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

#[test]
fn live_voice_is_neither_declared_nor_opened() {
    let spec = spec();
    assert!(spec.conversation.is_none() && spec.voices.is_empty());
    let talk = Conversation {
        instructions: String::new(),
        context: PASSAGE.into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: None,
        actions: Vec::new(),
    };
    let bench = Bench::<Antigravity>::open(&spec, Operation::Conversation(talk));
    assert_eq!(failure(&bench).0, Problem::Unsupported);
    assert_eq!(bench.written, Vec::<Value>::new());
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
        self.0.tool = Some(tool.to_owned());
    }
}

wordperch_harness::agent_harness_contract!(Antigravity, Program, MANIFEST);
