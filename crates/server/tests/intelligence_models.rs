#![expect(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod store;
}

mod model_calls {
    mod explain;
    mod sweep;
}

use std::sync::{Arc, Mutex};
use wordperch_server::Domains;

use support::store::{Open, store};
use wordperch_intelligence::assistant::models::{self, Runner};
use wordperch_intelligence::gate::{self, Gated, Outcome, Receipt};
use wordperch_intelligence::rules::ask::{self, ANSWER_LAYOUTS, Asked, Draft as AskDraft, DraftMoment, UNANSWERED};
use wordperch_intelligence::rules::scope::{Passage, Scope};
use wordperch_intelligence::tasks::model::{Event, Status, TaskKind};
use wordperch_intelligence::tasks::store::{Start, Tasks};
use wordperch_intelligence_api::assistant::models::Chat;
use wordperch_intelligence_api::rules::history::History;
use wordperch_providers::accounts::Entry;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::routes::{self, AccountRoute};
use wordperch_providers::task::{AnswerForm, Citation, StudyItem, StudySpec};
use wordperch_providers::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Draft, Failure, Problem,
    Providers, SignIn, TaskRequest, TaskResult,
};
use wordperch_store::Error;
use wordperch_store::Store;

const MODEL: &str = "synthetic/lantern-small:free";
const PASSAGE: &str = "Mara rowed to the lighthouse before the storm, carrying the brass key.";
const OP: &str = "5eedd100-0000-4000-8000-000000000001";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    task: String,
    model: Option<String>,
    passages: Vec<String>,
    word: Option<String>,
    translate_to: Option<String>,
    prose: bool,
}

struct Scripted {
    declaration: Declaration,
    seen: Mutex<Vec<Seen>>,
}

impl AccountProvider for Scripted {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }
    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }
    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async { Err(Failure::new(Problem::Unsupported)) })
    }
    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async { Ok(Disconnection::Removed) })
    }
    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        self.seen.lock().unwrap().push(Seen {
            task: request.task.clone(),
            model: request.model.clone(),
            passages: request.passages.clone(),
            word: request.word.clone(),
            translate_to: request.translate_to.clone(),
            prose: request.prose,
        });
        Box::pin(async move {
            let draft = match request.task.as_str() {
                "ask" if request.prose => {
                    (request.on_reasoning)("Reading the passage.", false);
                    (request.on_text)("She rowed ");
                    (request.on_text)("there [1].");
                    Draft::Prose {
                        text: "She rowed there [1].".into(),
                        reasoning: "Reading the passage.".into(),
                    }
                }
                "ask" => Draft::Answer {
                    title: "Mara".into(),
                    subtitle: String::new(),
                    facts: vec!["Mara rowed to the lighthouse before the storm.".into()],
                    because: String::new(),
                    citations: vec![Citation {
                        passage: 0,
                        label: "Mara rowed to the lighthouse".into(),
                    }],
                    follow_ups: vec![],
                    form: Some(AnswerForm::TrailSummary),
                },
                "word" => Draft::Definition {
                    part_of_speech: "Noun".into(),
                    definition: "A small metal tool that opens a lock.".into(),
                    translation: if request.translate_to.is_some() {
                        "llave".into()
                    } else {
                        String::new()
                    },
                    sentence: String::new(),
                },
                _ => Draft::Explanation {
                    meaning: "She went ahead of the weather.".into(),
                    evidence: "before the storm".into(),
                },
            };
            Ok(TaskResult {
                draft,
                usage: gate::Usage::default(),
            })
        })
    }
    fn usage<'a>(
        &'a self,
        _reader: &'a str,
        _reference: &'a str,
    ) -> BoxFuture<'a, Result<Option<gate::Usage>, Failure>> {
        Box::pin(async { Ok(None) })
    }
}

fn capability(task: &'static str, prose: bool) -> Capability {
    Capability { task, prose }
}

fn account(id: &'static str, tasks: Vec<Capability>) -> (Arc<Scripted>, Entry) {
    let (label, recipient) = match id {
        "claude" => ("Claude", "anthropic"),
        "home" => ("Home", "local"),
        _ => ("OpenRouter", "openrouter"),
    };
    let scripted = Arc::new(Scripted {
        declaration: Declaration {
            id: id.into(),
            label: label.into(),
            recipient: recipient.into(),
            payer: if id == "home" { "local" } else { "reader" }.into(),
            tasks,
            cost: "Your plan.".into(),
            data_handling: "The passages.".into(),
            monogram: None,
            via: None,
        },
        seen: Mutex::default(),
    });
    let entry = Entry {
        id: id.into(),
        label: "Synthetic".into(),
        domain: "example.invalid".into(),
        connections: Arc::new(ReaderProviders::new(Arc::<Scripted>::clone(&scripted))),
        method: "api_key",
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    };
    (scripted, entry)
}

fn open_router() -> (Arc<Scripted>, Arc<AccountRoute>) {
    let tasks = ["explain", "ask", "xray", "word"]
        .into_iter()
        .map(|t| capability(t, t == "ask"))
        .collect();
    let (scripted, entry) = account("openrouter", tasks);
    (scripted, Arc::new(routes::open_router(entry, MODEL.into())))
}

fn settings(store: &Store, revision: i64, json: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO ai_preference(principal_id,revision,settings) VALUES('ann',?,?)",
                rusqlite::params![revision, json],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

fn accepted(store: &Store) {
    settings(store, 1, r#"{"openRouterFreeAcceptedAt":1797268100}"#);
}

fn receipt(store: &Store, id: &str) -> Option<(String, String)> {
    store
        .read(|db| {
            use rusqlite::OptionalExtension as _;
            db.query_row("SELECT state,model FROM ai_operation WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(Error::from)
        })
        .unwrap()
}

fn scope() -> Scope {
    Scope {
        up_to: Some(1),
        passages: vec![Passage {
            chapter: 1,
            href: "c1.xhtml".into(),
            start: 0,
            end: i32::try_from(PASSAGE.encode_utf16().count()).unwrap(),
            text: PASSAGE.encode_utf16().collect(),
        }],
        notes: vec![],
    }
}

fn pending(question: &str) -> ask::Pending {
    match ask::ask(&scope(), question, None) {
        Asked::Pending(pending) => Ok(*pending),
        Asked::Done(answer) => Err(answer),
    }
    .unwrap()
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result {
        Err(Error::Failure(code)) => Ok(code),
        other => Err(other),
    }
    .unwrap()
}

#[test]
fn an_account_is_resolved_from_the_readers_choice() {
    let (_dir, store) = store();
    let (_, route) = open_router();
    let routes = vec![Arc::clone(&route)];
    let resolve = |requested: Option<&str>, task: &str| {
        store.read(|db| models::resolve::<Providers>(db, "ann", Some("b1"), task, requested, &routes))
    };
    assert!(resolve(Some("source"), "ask").unwrap().is_none());
    assert!(resolve(None, "ask").unwrap().is_none(), "auto runs no model here");
    assert_eq!(
        code(resolve(Some("account:claude"), "ask")),
        "intelligence_account_required"
    );
    assert_eq!(
        code(resolve(Some("account:openrouter"), "quiz")),
        "provider_task_unsupported"
    );
    assert_eq!(code(resolve(Some("ollama:local"), "ask")), "provider_grant_required");
    assert_eq!(code(resolve(Some("account:openrouter"), "talk")), "invalid_question");
    settings(&store, 3, r#"{"tasks":{"word":"account:openrouter"}}"#);
    let choice = resolve(None, "word").unwrap().unwrap();
    assert_eq!(
        (choice.model(), choice.gate.preferences, choice.gate.task.as_str()),
        (MODEL, 3, "word")
    );
    assert_eq!(choice.profile(), "account:openrouter");
    assert!(choice.prose(), "OpenRouter's Ask writes prose");
    let provider = choice.provider();
    assert_eq!(
        (
            provider.label.as_str(),
            provider.account.as_deref(),
            provider.via.as_deref(),
            provider.free
        ),
        ("Free · OpenRouter", Some("your key"), None, true)
    );
    let picked = choice.clone().picking("ann", Some("synthetic/lantern-large"));
    assert_eq!(
        (picked.model(), picked.requested.as_deref()),
        ("synthetic/lantern-large", Some("synthetic/lantern-large"))
    );
    assert_eq!(picked.gate.route.provider.label, "OpenRouter", "a paid pick isn't free");
    for refused in ["not a model", MODEL, &"a/".repeat(101)] {
        assert_eq!(
            choice.clone().picking("ann", Some(refused)).requested,
            None,
            "{refused}"
        );
    }
    keep_private(&store);
    assert_eq!(code(resolve(None, "word")), "intelligence_book_private");
}

fn keep_private(store: &Store) {
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,private,revision) VALUES('ann','b1',1,1)";
    store.write(|tx| Ok::<_, Error>(tx.execute(private, [])?)).unwrap();
}

#[test]
fn a_model_on_this_server_is_kept_from_a_private_book_like_any_other() {
    let (_dir, store) = store();
    keep_private(&store);
    for (id, asked) in [("home", "account:home"), ("claude", "account:claude")] {
        let route = Arc::new(routes::plain(account(id, vec![capability("ask", true)]).1));
        let offered = [Arc::clone(&route)];
        let answer =
            |book| store.read(|db| models::resolve::<Providers>(db, "ann", Some(book), "ask", Some(asked), &offered));
        assert!(answer("b2").unwrap().is_some(), "{id} works for another book");
        assert_eq!(code(answer("b1")), "intelligence_book_private", "{id}");
    }
}

fn resolved(store: &Store, route: &Arc<AccountRoute>, task: &str) -> models::Choice<Providers> {
    store
        .read(|db| {
            models::resolve(
                db,
                "ann",
                Some("b1"),
                task,
                Some("account:openrouter"),
                &[Arc::clone(route)],
            )
        })
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn ask_and_word_run_as_one_task_each_through_the_gate() {
    let (_dir, store) = store();
    accepted(&store);
    let tasks = Tasks::new(Arc::clone(&store));
    let (scripted, route) = open_router();
    let choice = resolved(&store, &route, "ask");
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let runner = Runner {
        gated,
        reader: "ann",
        book: Some("b1"),
    };
    let asked = pending("Where did Mara row?");
    let draft = runner
        .answer::<Domains, _>(&choice, "ask", &asked.brief, None, Some(OP))
        .await
        .unwrap();
    assert_eq!(draft.open_ui.as_deref(), Some(ANSWER_LAYOUTS[1]));
    assert_eq!(
        draft.moments,
        [DraftMoment {
            excerpt: 0,
            label: "Mara rowed to the lighthouse".into()
        }]
    );
    let answer = models::finish(asked, Ok(draft), false).unwrap();
    assert!(answer.written);
    assert_eq!(answer.components, ["Trail", "Summary"]);
    assert_eq!(receipt(&store, OP), Some(("completed".into(), MODEL.into())));
    let task = tasks.get("ann", OP).unwrap().unwrap();
    assert_eq!(
        (task.kind, task.status, task.title.as_str()),
        (TaskKind::Ask, Status::Done, "Where did Mara row?")
    );
    assert_eq!(task.provider.unwrap().label, "Free · OpenRouter");

    let word = choice.clone().picking("ann", Some("synthetic/lantern-large"));
    let defined = runner
        .word::<Domains, _>(
            &word,
            "key",
            PASSAGE,
            None,
            Some("5eedd100-0000-4000-8000-000000000002"),
        )
        .await;
    assert_eq!(code(defined), "provider_grant_required", "the choice was made for Ask");
    let word = resolved(&store, &route, "word").picking("ann", Some("synthetic/lantern-small:free"));
    let translated = runner
        .word::<Domains, _>(
            &word,
            "key",
            PASSAGE,
            Some("Spanish"),
            Some("5eedd100-0000-4000-8000-000000000003"),
        )
        .await
        .unwrap();
    assert_eq!(translated.translation, "llave");
    let task = tasks
        .get("ann", "5eedd100-0000-4000-8000-000000000003")
        .unwrap()
        .unwrap();
    assert_eq!((task.kind, task.title.as_str()), (TaskKind::Word, "Translate “key”"));
    let seen = scripted.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2, "nothing was sent for a choice that doesn't hold");
    assert_eq!((seen[0].task.as_str(), seen[0].model.as_deref()), ("ask", None));
    assert_eq!(
        (
            seen[1].task.as_str(),
            seen[1].word.as_deref(),
            seen[1].translate_to.as_deref()
        ),
        ("word", Some("key"), Some("Spanish"))
    );
    assert_eq!(seen[1].passages, [PASSAGE]);
}

#[tokio::test]
async fn a_conversations_prose_streams_onto_its_task() {
    let (_dir, store) = store();
    accepted(&store);
    let tasks = Tasks::new(Arc::clone(&store));
    let (scripted, route) = open_router();
    let choice = store
        .read(|db| models::resolve::<Providers>(db, "ann", Some("b1"), "ask", Some("account:openrouter"), &[route]))
        .unwrap()
        .unwrap();
    let mut stream = tasks.subscribe("ann").unwrap();
    let mut start = Start::new(Some("ann".into()), OP, TaskKind::Ask, "Where did Mara row?");
    start.book = Some("b1".into());
    start.provider = Some(choice.provider());
    let handle = tasks.start(start).unwrap();
    let asked = pending("Where did Mara row?");
    let brief = asked.brief.clone();
    let answer = tasks
        .run(
            &handle,
            Box::pin(async {
                let gated = Gated {
                    tasks: &tasks,
                    current: Some(&handle),
                    link: None,
                    library: &Open,
                    runs: true,
                };
                let runner = Runner {
                    gated,
                    reader: "ann",
                    book: Some("b1"),
                };
                let chat = Chat {
                    title: "Where did Mara row?".into(),
                    question: "Where did Mara row?".into(),
                    history: History::default(),
                    about: None,
                    known: None,
                    passages: brief.excerpts.clone(),
                    aloud: None,
                    drawing: None,
                };
                models::prose(asked, runner.chat::<Domains, _>(&choice, chat, Some(OP)).await)
            }),
        )
        .await
        .unwrap();
    assert_eq!(answer.prose.as_deref(), Some("She rowed there [1]."));
    assert_eq!(answer.moments.len(), 1);
    assert!(scripted.seen.lock().unwrap()[0].prose);
    assert_eq!(receipt(&store, OP), Some(("completed".into(), MODEL.into())));
    let mut text = String::new();
    while let Ok(Some(event)) = tokio::time::timeout(std::time::Duration::from_millis(50), stream.next()).await {
        if let Event::Text { delta, .. } = event {
            text.push_str(&delta);
        }
    }
    assert_eq!(text, "She rowed there [1].");
    assert_eq!(tasks.get("ann", OP).unwrap().unwrap().status, Status::Done);
}

#[tokio::test]
async fn a_chat_without_a_book_is_answered_and_its_receipt_names_none() {
    use wordperch_providers_api::task::Turn;

    let (_dir, store) = store();
    accepted(&store);
    let tasks = Tasks::new(Arc::clone(&store));
    let (scripted, route) = open_router();
    let choice = store
        .read(|db| models::resolve::<Providers>(db, "ann", None, "ask", Some("account:openrouter"), &[route]))
        .unwrap()
        .unwrap();
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let runner = Runner {
        gated,
        reader: "ann",
        book: None,
    };
    let chat = Chat {
        title: "What should I read next?".into(),
        question: "What should I read next?".into(),
        history: History {
            turns: vec![Turn {
                by_reader: true,
                text: "Hello".into(),
                model: None,
            }],
            left_out: 0,
        },
        about: None,
        known: None,
        passages: Vec::new(),
        aloud: None,
        drawing: None,
    };
    let written = runner.chat::<Domains, _>(&choice, chat, Some(OP)).await.unwrap();
    assert_ne!(written.text, "");
    let seen = scripted.seen.lock().unwrap().clone();
    assert!(seen[0].prose && seen[0].passages.is_empty());
    let book: Option<String> = store
        .read(|db| {
            db.query_row("SELECT book_id FROM ai_operation WHERE id=?", [OP], |r| r.get(0))
                .map_err(Error::from)
        })
        .unwrap();
    assert_eq!(book, None);
    store
        .read(|db| models::recheck(db, "ann", None, Some(&choice)))
        .unwrap();
}

#[tokio::test]
async fn the_free_terms_and_a_stopped_server_refuse_before_anything_is_sent() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let (scripted, route) = open_router();
    let choice = store
        .read(|db| models::resolve::<Providers>(db, "ann", Some("b1"), "ask", Some("account:openrouter"), &[route]))
        .unwrap()
        .unwrap();
    let brief = pending("Where did Mara row?").brief;
    let gated = Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: false,
    };
    let off = Runner {
        gated,
        reader: "ann",
        book: Some("b1"),
    };
    assert_eq!(
        code(off.answer::<Domains, _>(&choice, "ask", &brief, None, Some(OP)).await),
        "openrouter_unavailable"
    );
    assert!(tasks.get("ann", OP).unwrap().is_none());
    let runner = Runner {
        gated: Gated { runs: true, ..gated },
        reader: "ann",
        book: Some("b1"),
    };
    let refused = runner
        .answer::<Domains, _>(&choice, "ask", &brief, None, Some(OP))
        .await;
    assert_eq!(code(refused), "openrouter_free_consent_required");
    assert_eq!(receipt(&store, OP), None);
    assert_eq!(tasks.get("ann", OP).unwrap().unwrap().status, Status::Refused);
    assert!(scripted.seen.lock().unwrap().is_empty());
}

#[test]
fn a_conversations_answer_is_the_models_words_or_fails() {
    let failed = || Err(Error::Failure("openrouter_failed"));
    assert_eq!(
        code(models::finish(pending("Where did Mara row?"), failed(), true)),
        UNANSWERED
    );
    let fallback = models::finish(pending("Where did Mara row?"), failed(), false).unwrap();
    assert!(!fallback.written, "Ask's own screen keeps the passages");
    let stopped = models::finish(
        pending("Where did Mara row?"),
        Err(Error::Failure("ai_task_stopped")),
        false,
    );
    assert_eq!(code(stopped), "ai_task_stopped");
    let busy = models::finish(
        pending("Where did Mara row?"),
        Err(Error::Failure("openrouter_busy")),
        true,
    );
    assert_eq!(code(busy), "openrouter_busy");
    let ungrounded = AskDraft {
        facts: vec!["Mara flew to the moon.".into()],
        ..AskDraft::default()
    };
    assert_eq!(
        code(models::finish(pending("Where did Mara row?"), Ok(ungrounded), true)),
        UNANSWERED
    );
    let silent = models::prose(pending("Where did Mara row?"), Ok(ask::Prose::default()));
    assert_eq!(code(silent), UNANSWERED);
}
