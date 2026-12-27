#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::path::PathBuf;

use serde_json::{Value, json};
use wordperch_core::language::Language;
use wordperch_intelligence::catalog::{self, ModelOption};
use wordperch_intelligence::preferences::Preferences;
use wordperch_intelligence::tasks::model::{
    Action, Context, Event, Message, ModelChoice, Origin, Part, Queue, ReasoningSource, ReasoningState, Refusal, Role,
    Scope, Sent, Status, Step, StepKind, Task, TaskError, TaskKind, TaskProvider, Thread, ToolCall, ToolState,
};
use wordperch_intelligence::tasks::wire::{self, Mode, Wire};

fn fixture(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/intelligence")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

const TRICKY: &str = "Quote \" backslash \\ newline \n tab \t nul \u{0} bell \u{7} del \u{7f} nbsp \u{a0} line sep \u{2028} para sep \u{2029} snowman ☃ book 📚 slash / angle < > & '";

fn provider() -> TaskProvider {
    TaskProvider {
        id: "account:openrouter".into(),
        label: "OpenRouter".into(),
        monogram: "O".into(),
        account: Some("your key".into()),
        model: Some("synthetic/lantern-small:free".into()),
        via: Some("OpenCode".into()),
        free: true,
        plan: None,
    }
}

fn task(kind: TaskKind, status: Status) -> Task {
    Task {
        id: format!("t-{}", kind.as_str()),
        kind,
        status,
        origin: Origin::Reader,
        title: "A task".into(),
        book: None,
        book_title: None,
        thread: None,
        message: None,
        provider: None,
        steps: Vec::new(),
        started_at: 1_700_000_000_000,
        finished_at: None,
        problem: None,
        error: None,
        refusal: None,
        stopped_by: None,
        cancellable: false,
        mode: None,
        queue: None,
        sent: None,
        retryable: false,
        summary: None,
    }
}

fn full() -> Task {
    Task {
        id: "t1".into(),
        kind: TaskKind::Ask,
        status: Status::Failed,
        origin: Origin::Background,
        title: "Ask about the key".into(),
        book: Some("b1".into()),
        book_title: Some("The River Book".into()),
        thread: Some("th1".into()),
        message: Some("m1".into()),
        provider: Some(provider()),
        steps: vec![step(StepKind::Sending, "Sending", 1, Some((2, "Sent", 1)))],
        started_at: 1_700_000_000_000,
        finished_at: Some(1_700_000_001_000),
        problem: Some("openrouter_unavailable".into()),
        error: Some(TaskError {
            code: "openrouter_unavailable".into(),
            message: "OpenRouter isn't answering.".into(),
        }),
        refusal: Some(Refusal {
            reason: "budget".into(),
            code: "ai_budget_reached".into(),
            message: "Today's limit is reached.".into(),
            book: Some("b1".into()),
            used: Some(10),
            limit: Some(10),
        }),
        stopped_by: Some("reader".into()),
        cancellable: true,
        mode: Some("ask".into()),
        queue: Some(Queue {
            position: 2,
            reason: "one_at_a_time".into(),
            after_task: Some("t0".into()),
        }),
        sent: Some(Sent {
            passages: 0,
            notes: 0,
            destination: "OpenRouter".into(),
        }),
        retryable: true,
        summary: Some("Mara kept it.".into()),
    }
}

fn step(kind: StepKind, label: &str, at: i64, ended: Option<(i64, &str, i32)>) -> Step {
    Step {
        kind,
        label: label.into(),
        at,
        ended_at: ended.map(|e| e.0),
        done_label: ended.map(|e| e.1.into()),
        count: ended.map(|e| e.2),
    }
}

fn call(state: ToolState, full: bool) -> ToolCall {
    ToolCall {
        call_id: "c1".into(),
        tool: "search_book".into(),
        label: "Searching the book".into(),
        input: if full {
            "{\"query\":\"key\"}".into()
        } else {
            String::new()
        },
        state,
        result: full.then(|| "3 passages".into()),
        count: full.then_some(3),
        chars: full.then_some(1200),
        seconds: full.then_some(2),
    }
}

fn parts() -> Vec<Part> {
    let action = |id: &str, done: bool| Action {
        id: id.into(),
        contract: "note.create".into(),
        title: "Save a note".into(),
        preview: "The key".into(),
        confirm_label: "Save".into(),
        state: if done { "done" } else { "proposed" }.into(),
        undo_until: done.then_some(99),
        result: done.then(|| "Saved".into()),
    };
    let citation = |full: bool| Part::Citation {
        label: "Chapter 2".into(),
        chapter: full.then_some(2),
        chapter_title: None,
        quote: full.then(|| "the key".into()),
        before: None,
        after: None,
        href: full.then(|| "/read/b1#c2".into()),
        start: full.then_some(10),
        end: full.then_some(20),
        n: full.then_some(1),
        origin: None,
        thread: None,
        message_id: None,
        page: None,
        block: None,
        book: None,
    };
    let drawn = |program: &str, components: &[&str]| Part::OpenUi {
        program: program.into(),
        components: components.iter().map(|&name| name.into()).collect(),
    };
    vec![
        Part::Text {
            text: "Mara left the key by the river.".into(),
        },
        citation(false),
        citation(true),
        drawn("root = Card([])", &[]),
        drawn("root = Card([title])", &["Card", "Title"]),
        Part::Action {
            action: action("a1", false),
        },
        Part::Action {
            action: action("a2", true),
        },
        Part::FollowUps {
            items: vec!["Who is Jory?".into(), "What river?".into()],
        },
        Part::FollowUps { items: vec![] },
        Part::Card {
            kind: "quiz".into(),
            data: json!({"questions": ["Q1"], "n": 1}),
        },
        Part::Problem {
            code: "openrouter_unavailable".into(),
            message: "OpenRouter isn't answering.".into(),
            retryable: false,
        },
        Part::Problem {
            code: "openrouter_free_busy".into(),
            message: "Busy.".into(),
            retryable: true,
        },
        Part::Reasoning {
            text: "Thinking.".into(),
            seconds: None,
            state: ReasoningState::Done,
            source: ReasoningSource::Raw,
            started_at: None,
        },
        Part::Reasoning {
            text: "Thinking.".into(),
            seconds: Some(3),
            state: ReasoningState::Streaming,
            source: ReasoningSource::Summary,
            started_at: Some(7),
        },
        Part::ToolCall(call(ToolState::Running, false)),
    ]
}

fn thread(full: bool) -> Thread {
    Thread {
        id: "th1".into(),
        title: if full { "Keys \"and\" rivers" } else { "Keys" }.into(),
        mode: if full { "explain" } else { "ask" }.into(),
        book: full.then(|| "b1".into()),
        book_title: full.then(|| "The River Book".into()),
        project: None,
        project_name: None,
        pinned: full,
        archived: full,
        choice: full.then(|| ModelChoice {
            account: "account:openrouter".into(),
            model: Some("synthetic/lantern-small:free".into()),
        }),
        created_at: 1,
        updated_at: 2,
        preview: full.then(|| "Where did…".into()),
        live_task: full.then(|| "t1".into()),
        messages: if full { 4 } else { 0 },
        later: false,
        found: None,
    }
}

fn message(id: &str, role: Role, at: i64) -> Message {
    Message {
        id: id.into(),
        thread: "th1".into(),
        role,
        parts: vec![],
        context: vec![],
        task: None,
        provider: None,
        sent: None,
        elapsed_ms: None,
        scope: None,
        created_at: at,
    }
}

fn frames() -> Vec<Event> {
    use TaskKind as K;
    let kinds = [
        K::Ask,
        K::Explain,
        K::Recap,
        K::Quiz,
        K::Compare,
        K::Word,
        K::Describe,
        K::Talk,
        K::PrepareBooks,
        K::HomeEdition,
        K::StudyPrompt,
        K::Preview,
        K::Other,
    ];
    let statuses = [
        Status::Queued,
        Status::Running,
        Status::Done,
        Status::Stopped,
        Status::Failed,
        Status::Refused,
    ];
    let changed = |t: Task| Event::Changed(Box::new(t));
    let mut out = vec![
        Event::Snapshot(vec![]),
        Event::Snapshot(vec![task(K::Ask, Status::Running), full()]),
    ];
    out.extend(kinds.iter().map(|k| changed(task(*k, Status::Done))));
    out.extend(statuses.iter().map(|s| changed(task(K::Explain, *s))));
    for origin in [Origin::Reader, Origin::Background, Origin::Preview] {
        out.push(changed(Task {
            origin,
            ..task(K::Recap, Status::Queued)
        }));
    }
    out.push(changed(full()));
    out.extend(stream_frames());
    out.push(Event::Ping);
    out.extend(conversation_frames());
    out
}

fn stream_frames() -> Vec<Event> {
    let steps = [
        StepKind::Waiting,
        StepKind::Finding,
        StepKind::Reading,
        StepKind::CheckingNotes,
        StepKind::Sending,
        StepKind::Writing,
        StepKind::Listening,
        StepKind::Speaking,
        StepKind::Saving,
        StepKind::Other,
    ];
    let id = || "t1".to_owned();
    let mut out: Vec<Event> = steps
        .iter()
        .map(|k| Event::Step {
            id: id(),
            step: step(*k, "Working", 1_700_000_000_000, None),
        })
        .collect();
    out.push(Event::Step {
        id: id(),
        step: step(StepKind::Reading, "Reading", 1, Some((2, "Read 3 passages", 3))),
    });
    for delta in ["Mara left the key", TRICKY, ""] {
        out.push(Event::Text {
            id: id(),
            delta: delta.into(),
        });
    }
    out.push(Event::Reasoning {
        id: id(),
        delta: "Thinking about the river.".into(),
        source: ReasoningSource::Raw,
    });
    out.push(Event::Reasoning {
        id: id(),
        delta: "A summary.".into(),
        source: ReasoningSource::Summary,
    });
    out.push(Event::Tool {
        id: id(),
        call: call(ToolState::Running, false),
    });
    for state in [
        ToolState::Running,
        ToolState::Done,
        ToolState::Failed,
        ToolState::Refused,
    ] {
        out.push(Event::Tool {
            id: id(),
            call: call(state, true),
        });
    }
    out
}

fn conversation_frames() -> Vec<Event> {
    vec![
        Event::Thread(Box::new(thread(false))),
        Event::Thread(Box::new(thread(true))),
        Event::Message(Box::new(message("m1", Role::Reader, 3))),
        Event::Message(Box::new(Message {
            parts: parts(),
            context: vec![
                Context {
                    kind: "book".into(),
                    label: "The River Book".into(),
                    book: None,
                    up_to_chapter: None,
                    quote: None,
                    locator: None,
                },
                Context {
                    kind: "passage".into(),
                    label: "Chapter 2".into(),
                    book: Some("b1".into()),
                    up_to_chapter: Some(2),
                    quote: Some("the key".into()),
                    locator: Some("epubcfi(/6/4)".into()),
                },
            ],
            task: Some("t1".into()),
            provider: Some(provider()),
            sent: Some(Sent {
                passages: 3,
                notes: 1,
                destination: "OpenRouter".into(),
            }),
            elapsed_ms: Some(1234),
            scope: Some(Scope { up_to_chapter: Some(2) }),
            ..message("m2", Role::Assistant, 4)
        })),
        Event::Message(Box::new(Message {
            scope: Some(Scope::default()),
            ..message("m3", Role::Assistant, 5)
        })),
    ]
}

#[test]
fn every_stream_frame_is_written_as_its_vector() {
    let vectors = fixture("stream.json");
    let expected = vectors["frames"].as_array().unwrap();
    let events = frames();
    assert_eq!(events.len(), expected.len());
    for (event, frame) in events.iter().zip(expected) {
        let line = wire::line(event);
        assert_eq!(line.strip_suffix('\n'), frame["line"].as_str(), "{}", frame["name"]);
    }
}

#[test]
fn stored_parts_read_back_to_the_same_lines() {
    let Event::Message(message) = &frames()[frames().len() - 2] else {
        panic!()
    };
    let parts: Vec<Part> = serde_json::from_str(&wire::text(&message.parts, Mode::Lean)).unwrap();
    assert_eq!(parts, message.parts);
    let context: Vec<Context> = serde_json::from_str(&wire::text(&message.context, Mode::Lean)).unwrap();
    assert_eq!(context, message.context);
}

fn option(o: &Value) -> ModelOption {
    let s = |k: &str| o[k].as_str().unwrap().to_owned();
    ModelOption {
        id: s("id"),
        label: s("label"),
        service: s("service"),
        destination: s("destination"),
        tasks: vec!["ask".into()],
        status: s("status"),
        billing: s("billing"),
    }
}

#[test]
fn openrouter_list_reads_as_its_vector() {
    let vectors = fixture("catalog.json");
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/intelligence/openrouter-models.json");
    let listed = catalog::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(listed.wire(Mode::Full), vectors["parsed"]);
    for broken in vectors["broken"].as_array().unwrap() {
        let out = catalog::parse(broken["body"].as_str().unwrap());
        match broken.get("ids") {
            Some(ids) => {
                let got: Vec<String> = out.unwrap().into_iter().map(|m| m.id).collect();
                assert_eq!(json!(got), *ids, "{}", broken["body"]);
            }
            None => assert!(out.is_err(), "{}", broken["body"]),
        }
    }
}

#[test]
fn accounts_are_written_as_their_vectors() {
    let vectors = fixture("catalog.json");
    for case in vectors["accounts"].as_array().unwrap() {
        assert_eq!(
            catalog::account(&option(&case["option"]), Language::English).wire(Mode::Full),
            case["account"],
            "{}",
            case["option"]
        );
    }
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/intelligence/openrouter-models.json");
    let listed = catalog::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in vectors["openRouterAccounts"].as_array().unwrap() {
        let settings: Preferences = serde_json::from_value(case["settings"].clone()).unwrap();
        let models = if case["catalogue"] == json!(true) {
            listed.as_slice()
        } else {
            &[]
        };
        let account = catalog::open_router_account(&option(&case["option"]), &settings, models, Language::English);
        assert_eq!(
            account.wire(Mode::Full),
            case["account"],
            "{} {}",
            case["option"],
            case["settings"]
        );
    }
}

#[test]
fn a_plan_is_named_as_a_plan_and_a_key_as_a_key() {
    let named = |billing: &str| {
        let option = ModelOption {
            id: "account:sample".into(),
            label: "sample".into(),
            service: "Sample".into(),
            destination: "openai".into(),
            tasks: vec!["ask".into()],
            status: "ready".into(),
            billing: billing.into(),
        };
        let account = catalog::account(&option, Language::English);
        (account.account, account.cost_line)
    };
    for plan in ["chatgpt-plan", "claude-plan", "allowance"] {
        assert_eq!(
            named(plan),
            (Some("your plan".to_owned()), "Uses your plan's limits".to_owned())
        );
    }
    assert_eq!(
        named("personal-credits"),
        (Some("your key".to_owned()), "Uses your key's credits".to_owned())
    );
}

#[test]
fn every_kind_of_chat_starts_with_the_model_last_used_that_still_answers() {
    let account = |id: &str, status: &str| ModelOption {
        id: format!("account:{id}"),
        label: id.into(),
        service: id.into(),
        destination: "openai".into(),
        tasks: vec!["ask".into()],
        status: status.into(),
        billing: "allowance".into(),
    };
    let options = [
        account("away", "needs_sign_in"),
        account("older", "ready"),
        account("newer", "ready"),
    ];
    let chose = |mode: &str, id: &str| (mode.to_owned(), ModelChoice::account(format!("account:{id}")));
    let models = catalog::of(&catalog::Inputs {
        options: &options,
        chosen: &[chose("words", "away"), chose("ask", "newer"), chose("explain", "older")],
        ..catalog::Inputs::default()
    });
    assert_ne!(models.defaults.len(), 0);
    for (mode, choice) in &models.defaults {
        assert_eq!(choice.account, "account:newer", "{mode}");
    }
}
