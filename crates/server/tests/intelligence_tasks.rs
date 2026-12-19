#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::sync::Arc;
use std::time::Duration;
use wordperch_server::Domains;

use rusqlite::Connection;
use wordperch_intelligence::gate::scripted::{Beat, Scripted};
use wordperch_intelligence::gate::{self, Call, Choice, Library, Outcome, Request, Route, Usage};
use wordperch_intelligence::tasks::model::{
    Event, ModelChoice, Part, Queue, Sent, Status, StepKind, TaskKind, TaskProvider, ToolCall, ToolState,
};
use wordperch_intelligence::tasks::store::{self, Start, Tasks};
use wordperch_intelligence::threads::{
    Answer, Answerer, Filter, NewThread, Outgoing, ReaderAccounts, SharedAccounts, ThreadChange, Threads,
};
use wordperch_store::Error;
use wordperch_store::{DATABASE_FILE, Store, migrations};

fn store() -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);
         INSERT INTO library_series(id) VALUES('b1');",
    )
    .unwrap();
    drop(db);
    (dir, Arc::new(Store::open(&path).unwrap()))
}

fn sql<T>(store: &Store, query: &str, read: impl FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<T>) -> T {
    store
        .read(|db| db.query_row(query, [], read).map_err(Error::from))
        .unwrap()
}

const OP: &str = "11111111-2222-4333-8444-555555555555";

#[test]
fn the_sweep_fails_what_a_restart_left_running() {
    let (_dir, store) = store();
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO ai_task(id,principal_id,kind,status,origin,title,started_at) VALUES
                    ('a','ann','ask','running','reader','A',1),('b','ann','ask','queued','reader','B',1),
                    ('c','ann','ask','done','reader','C',1)",
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let swept = store.write(|tx| store::sweep(tx, 99)).unwrap();
    assert_eq!(swept, 2);
    let failed: i64 = sql(
        &store,
        "SELECT count(*) FROM ai_task WHERE status='failed' AND problem='server_restarted' AND finished_at=99",
        |r| r.get(0),
    );
    assert_eq!(failed, 2);
    let empty = Connection::open_in_memory().unwrap();
    assert_eq!(store::sweep(&empty, 1).unwrap(), 0);
}

#[tokio::test]
async fn a_task_runs_streams_and_ends_done() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let mut stream = tasks.subscribe("ann").unwrap();
    assert_eq!(stream.snapshot, Event::Snapshot(vec![]));
    let mut start = Start::new(Some("ann".into()), OP, TaskKind::Ask, "  Where is the key?  ");
    start.book = Some("b1".into());
    let handle = tasks.start(start).unwrap();
    let Some(Event::Changed(started)) = stream.next().await else {
        panic!()
    };
    assert_eq!(
        (started.title.as_str(), started.mode.as_deref(), started.cancellable),
        ("Where is the key?", Some("ask"), true)
    );
    assert_eq!(tasks.list("ann").unwrap().running.len(), 1);
    assert_eq!(tasks.list("bob").unwrap().running.len(), 0);
    let result = tasks
        .run(&handle, async {
            handle.running(StepKind::Reading, "Reading the book", Some(2));
            handle.running(StepKind::Reading, "Reading the book", Some(2));
            handle.sent(Sent {
                passages: 2,
                notes: 1,
                destination: "OpenRouter".into(),
            });
            handle.text("By the river.");
            Ok(7)
        })
        .await;
    assert_eq!(result.unwrap(), 7);
    let task = tasks.get("ann", OP).unwrap().unwrap();
    assert_eq!(task.status, Status::Done);
    assert_eq!(task.steps.len(), 1, "the same open step again is no change");
    assert_eq!(task.steps[0].done_label.as_deref(), Some("Read the book"));
    assert_eq!(task.summary.as_deref(), Some("Read 2 passages and 1 note"));
    assert!(tasks.running(OP).is_none());
    let mut kinds = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_millis(50), stream.next()).await {
        kinds.push(match event {
            Event::Step { .. } => "step",
            Event::Changed(_) => "task",
            Event::Text { .. } => "text",
            Event::Snapshot(_)
            | Event::Reasoning { .. }
            | Event::Tool { .. }
            | Event::Ping
            | Event::Thread(_)
            | Event::Message(_) => "other",
        });
    }
    assert_eq!(kinds, ["step", "task", "text", "task"]);
}

#[tokio::test]
async fn stop_ends_the_work_and_the_task() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let handle = tasks
        .start(Start::new(Some("ann".into()), OP, TaskKind::Explain, "Explain"))
        .unwrap();
    let runner = {
        let (tasks, handle) = (Arc::clone(&tasks), Arc::clone(&handle));
        tokio::spawn(async move {
            tasks
                .run(&handle, async {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    Ok(())
                })
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(matches!(
        tasks.cancel("bob", OP),
        Err(Error::Failure("ai_task_not_found"))
    ));
    let shown = tasks.cancel("ann", OP).unwrap();
    assert_eq!(shown.id, OP);
    let ended = runner.await.unwrap();
    assert!(matches!(ended, Err(Error::Failure("ai_task_stopped"))));
    let task = tasks.get("ann", OP).unwrap().unwrap();
    assert_eq!(
        (task.status, task.stopped_by.as_deref()),
        (Status::Stopped, Some("reader"))
    );
    assert!(!tasks.running(OP).is_some_and(|h| h.cancel("reader")));
}

#[tokio::test]
async fn failures_and_refusals_explain_themselves() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    for (id, reason, status, retryable) in [
        ("f", "provider_unavailable", Status::Failed, true),
        ("r", "intelligence_limit_daily", Status::Refused, false),
        ("b", "openrouter_free_busy", Status::Refused, true),
    ] {
        let handle = tasks
            .start(Start::new(Some("ann".into()), id, TaskKind::Ask, "Q"))
            .unwrap();
        let out: Result<(), Error> = tasks.run(&handle, async { Err(Error::Failure(reason)) }).await;
        assert!(out.is_err());
        let task = tasks.get("ann", id).unwrap().unwrap();
        assert_eq!((task.status, task.retryable), (status, retryable), "{reason}");
    }
    let refused = tasks.get("ann", "r").unwrap().unwrap().refusal.unwrap();
    assert_eq!(
        (refused.reason.as_str(), refused.message.as_str()),
        ("quota", "You've reached today's AI limit. Nothing was sent.")
    );
    assert_eq!(
        tasks.get("ann", "f").unwrap().unwrap().error.unwrap().code,
        "provider_unavailable"
    );
}

#[test]
fn an_operation_id_belongs_to_one_reader() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let first = tasks
        .start(Start::new(Some("ann".into()), OP, TaskKind::Ask, "Q"))
        .unwrap();
    let again = tasks
        .start(Start::new(Some("ann".into()), OP, TaskKind::Ask, "Q"))
        .unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert!(matches!(
        tasks.start(Start::new(Some("bob".into()), OP, TaskKind::Ask, "Q")),
        Err(Error::Failure("operation_reused"))
    ));
    first.end(Status::Done, None);
    assert!(matches!(
        tasks.start(Start::new(Some("bob".into()), OP, TaskKind::Ask, "Q")),
        Err(Error::Failure("operation_reused"))
    ));
}

#[test]
fn trails_keep_reasoning_and_tool_calls_for_the_answer() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let handle = tasks
        .start(Start::new(Some("ann".into()), OP, TaskKind::Ask, "Q"))
        .unwrap();
    handle.queued(
        "Waiting for the model",
        Queue {
            position: 1,
            reason: "model_busy".into(),
            after_task: None,
        },
    );
    assert_eq!(handle.task().status, Status::Queued);
    handle.reasoning("  Thinking  ", false);
    handle.reasoning("about it.", true);
    handle.tool(ToolCall {
        call_id: "c1".into(),
        tool: "search_book".into(),
        label: "Searching\n\n the   book".into(),
        input: String::new(),
        state: ToolState::Running,
        result: None,
        count: None,
        chars: None,
        seconds: None,
    });
    handle.text("Answer");
    handle.end(Status::Done, None);
    let parts = tasks.trail(OP);
    assert_eq!(parts.len(), 2);
    assert!(matches!(&parts[0], Part::Reasoning { text, seconds: Some(1), .. } if text == "Thinking  about it."));
    assert!(matches!(&parts[1], Part::ToolCall(c) if c.state == ToolState::Failed && c.label == "Searching the book"));
    assert!(tasks.trail(OP).is_empty(), "a trail is read once");
}

fn no_accounts() -> SharedAccounts {
    Arc::new(|_: &Connection| Ok(ReaderAccounts::default()))
}

fn new_thread(mode: &str, choice: Option<&str>) -> NewThread {
    NewThread {
        mode: mode.into(),
        book: None,
        title: None,
        choice: choice.map(ModelChoice::account),
    }
}

#[tokio::test]
async fn conversations_are_made_listed_changed_and_deleted() {
    let (_dir, store) = store();
    let threads = Arc::new(Threads::new(Tasks::new(Arc::clone(&store))));
    let accounts = no_accounts();
    let a = accounts.as_ref();
    let made = threads
        .create("ann", &new_thread("ask", Some("account:openrouter")), None, "t1", a)
        .unwrap();
    assert_eq!(
        (made.title.as_str(), made.preview.as_deref()),
        ("New conversation", Some("Ask"))
    );
    assert_eq!(made.choice, None, "no account of the reader's answers it");
    assert!(matches!(
        threads.create("ann", &new_thread("chat", None), None, "t2", a),
        Err(Error::Failure("invalid_ai_thread"))
    ));
    assert!(matches!(
        threads.create("ann", &new_thread("ask", Some("ollama")), None, "t2", a),
        Err(Error::Failure("invalid_ai_thread"))
    ));
    threads.create("ann", &new_thread("xray", None), None, "t3", a).unwrap();
    let change = ThreadChange {
        title: Some("  The key\nand more".into()),
        pinned: Some(true),
        ..ThreadChange::default()
    };
    let changed = threads.change("ann", "t3", &change, a).unwrap();
    assert_eq!(
        (changed.title.as_str(), changed.pinned, changed.preview.as_deref()),
        ("The key", true, Some("X-Ray"))
    );
    let listed = store.read(|db| threads.list(db, "ann", &Filter::default(), a)).unwrap();
    assert_eq!(
        listed.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["t3", "t1"]
    );
    let found = store
        .read(|db| {
            threads.list(
                db,
                "ann",
                &Filter {
                    q: Some(" key ".into()),
                    ..Filter::default()
                },
                a,
            )
        })
        .unwrap();
    assert_eq!(found.threads.len(), 1);
    assert_eq!(
        store
            .read(|db| threads.list(db, "bob", &Filter::default(), a))
            .unwrap()
            .threads
            .len(),
        0
    );
    assert!(matches!(
        threads.change("bob", "t3", &change, a),
        Err(Error::Failure("ai_thread_not_found"))
    ));
    threads.delete("ann", "t3", a).unwrap();
    assert!(matches!(
        threads.stop("ann", "t3", a),
        Err(Error::Failure("ai_thread_not_found"))
    ));
    assert!(!threads.stop_task("ann", "nothing", a).unwrap());
}

#[test]
fn favorites_are_kept_in_the_settings() {
    let (_dir, store) = store();
    let threads = Threads::new(Tasks::new(Arc::clone(&store)));
    let favorite = ModelChoice {
        account: "account:openrouter".into(),
        model: Some("synthetic/a:free".into()),
    };
    threads.favor("ann", std::slice::from_ref(&favorite)).unwrap();
    let saved: (i64, String) = sql(&store, "SELECT revision,settings FROM ai_preference", |r| {
        Ok((r.get(0)?, r.get(1)?))
    });
    assert_eq!(
        saved,
        (
            1,
            r#"{"chatFavorites":[{"account":"account:openrouter","model":"synthetic/a:free"}]}"#.into()
        )
    );
    threads.favor("ann", &[]).unwrap();
    let saved: (i64, String) = sql(&store, "SELECT revision,settings FROM ai_preference", |r| {
        Ok((r.get(0)?, r.get(1)?))
    });
    assert_eq!(saved, (2, "{}".into()));
    for bad in [
        vec![favorite.clone(), favorite.clone()],
        vec![ModelChoice::account(" ")],
    ] {
        assert!(matches!(
            threads.favor("ann", &bad),
            Err(Error::Failure("invalid_preferences"))
        ));
    }
    let unknown = [ModelChoice::account(" "), ModelChoice::account("ollama")];
    assert!(
        matches!(
            threads.favor("ann", &unknown),
            Err(Error::Failure("invalid_preferences"))
        ),
        "the first refusal wins"
    );
    assert!(matches!(
        threads.favor("ann", &unknown[1..]),
        Err(Error::Failure("invalid_ai_thread"))
    ));
}

#[tokio::test]
async fn a_message_is_answered_once_at_a_time() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let threads = Arc::new(Threads::new(Arc::clone(&tasks)));
    let accounts = no_accounts();
    threads
        .create(
            "ann",
            &new_thread("ask", Some("account:openrouter")),
            None,
            "t1",
            accounts.as_ref(),
        )
        .unwrap();
    let (release, wait) = tokio::sync::watch::channel(false);
    let answerer: Answerer = Arc::new(move |_question| {
        let mut wait = wait.clone();
        Box::pin(async move {
            drop(wait.wait_for(|go| *go).await);
            Ok(Answer {
                parts: vec![Part::Text {
                    text: "By the river.\nMore.".into(),
                }],
                scope: None,
                line: None,
            })
        })
    });
    let send = Outgoing {
        text: "Where is the key?".into(),
        operation_id: OP.into(),
        context: vec![],
        choice: Some(ModelChoice::account("account:openrouter")),
    };
    let first = threads
        .send("ann", "t1", &send, &accounts, Arc::clone(&answerer))
        .unwrap();
    assert_eq!(
        (first.thread.title.as_str(), first.thread.live_task.as_deref()),
        ("Where is the key?", Some(OP))
    );
    let other = Outgoing {
        operation_id: "11111111-2222-4333-8444-666666666666".into(),
        ..send.clone()
    };
    assert!(matches!(
        threads.send("ann", "t1", &other, &accounts, Arc::clone(&answerer)),
        Err(Error::Failure("ai_thread_busy"))
    ));
    let replay = threads
        .send("ann", "t1", &send, &accounts, Arc::clone(&answerer))
        .unwrap();
    assert_eq!(replay.message, first.message, "a retry is the same send");
    release.send_replace(true);
    for _ in 0..100 {
        if threads
            .thread(&Connection::open(store.path()).unwrap(), "ann", "t1", accounts.as_ref())
            .unwrap()
            .live_task
            .is_none()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let page = store
        .read(|db| threads.page(db, "ann", "t1", accounts.as_ref()))
        .unwrap();
    assert_eq!(page.messages.len(), 2);
    assert_eq!(page.thread.preview.as_deref(), Some("Ask · By the river."));
    let bad = Outgoing {
        text: "  ".into(),
        ..send
    };
    assert!(matches!(
        threads.send("ann", "t1", &bad, &accounts, answerer),
        Err(Error::Failure("invalid_question"))
    ));
}

struct Open;

impl Library<wordperch_store::Sqlite> for Open {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<String, Error>> + Send + 'a>> {
        Box::pin(async { Ok("The Lantern".to_owned()) })
    }

    fn evidence(&self, _db: &Connection) -> Result<(), Error> {
        Ok(())
    }
}

fn call(route: &str, charge: &str, free_terms: bool) -> Call {
    Call {
        reader: "ann".into(),
        book: "b1".into(),
        task: "ask".into(),
        choice: Choice {
            route: Route {
                id: route.into(),
                charge: charge.into(),
                paid: charge != "none",
                free_terms,
                provider: TaskProvider {
                    id: format!("account:{route}"),
                    label: "OpenRouter".into(),
                    monogram: "O".into(),
                    account: Some("your key".into()),
                    model: Some("synthetic/a:free".into()),
                    via: None,
                    free: true,
                },
                recipient: route.into(),
            },
            model: "synthetic/a:free".into(),
            preferences: 0,
            book: 0,
            task: "ask".into(),
        },
        operation: Some(OP.into()),
        title: Some("Where is the key?".into()),
        compares: None,
        study: None,
    }
}

fn request() -> Request {
    Request {
        passages: 2,
        model: "synthetic/a:free".into(),
    }
}

fn receipt(store: &Store) -> Option<(String, String, Option<i64>)> {
    store
        .read(|db| {
            use rusqlite::OptionalExtension as _;
            db.query_row("SELECT state,charge,ceiling FROM ai_operation WHERE id=?", [OP], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()
            .map_err(Error::from)
        })
        .unwrap()
}

#[tokio::test]
async fn the_gate_records_and_settles_a_call() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let provider = Scripted::answering("By the river.");
    let reply = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &provider,
        call("claude", "allowance", false),
        request(),
        true,
    )
    .await
    .unwrap();
    assert_eq!(reply.text, "By the river.");
    assert_eq!(receipt(&store), Some(("completed".into(), "allowance".into(), None)));
    let task = tasks.get("ann", OP).unwrap().unwrap();
    assert_eq!(task.status, Status::Done);
    assert_eq!(task.book_title.as_deref(), Some("The Lantern"));
    assert_eq!(
        task.steps.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(),
        ["Sent 2 passages to synthetic/a:free", "Writing"]
    );
    assert_eq!(task.summary.as_deref(), Some("Read 2 passages"));
}

#[tokio::test]
async fn the_gate_refuses_before_anything_is_sent() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let provider = Scripted::answering("never");
    let off = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &provider,
        call("openrouter", "unknown", false),
        request(),
        false,
    )
    .await;
    assert!(matches!(off, Err(Error::Failure("openrouter_unavailable"))));
    assert!(
        tasks.get("ann", OP).unwrap().is_none(),
        "nothing starts where models don't run"
    );
    let consent = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &provider,
        call("openrouter", "unknown", false),
        request(),
        true,
    )
    .await;
    assert!(matches!(
        consent,
        Err(Error::Failure("remote_provider_consent_required"))
    ));
    assert_eq!(receipt(&store), None);
    assert_eq!(tasks.get("ann", OP).unwrap().unwrap().status, Status::Refused);
    let free = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &provider,
        call("openrouter", "unknown", true),
        request(),
        true,
    )
    .await;
    assert!(matches!(free, Err(Error::Failure("openrouter_free_consent_required"))));
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO reader_permission(principal_id,daily_requests,updated_at) VALUES('ann',1,1)",
                [],
            )?;
            tx.execute(
                "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at)
                    VALUES('ann','earlier','b1','ask','m','claude','completed',?)",
                [wordperch_store::now()],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let limited = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &provider,
        call("claude", "allowance", false),
        request(),
        true,
    )
    .await;
    assert!(matches!(limited, Err(Error::Failure("intelligence_limit_daily"))));
}

#[tokio::test]
async fn a_spend_bound_is_reserved_and_a_refusal_costs_nothing() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO reader_spend_consent(principal_id,provider,per_task,daily,currency,accepted_at,revision)
                    VALUES('ann','openrouter',5000,12000,'USD',1,1)",
                [],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let refusing = Scripted::failing(vec![], "openrouter_credit", Outcome::Refused);
    let out = gate::run_local::<Domains>(
        &tasks,
        None,
        &Open,
        &refusing,
        call("openrouter", "unknown", false),
        request(),
        true,
    )
    .await;
    assert!(matches!(out, Err(Error::Failure("openrouter_credit"))));
    assert_eq!(receipt(&store), Some(("refused".into(), "none".into(), Some(5000))));
    assert_eq!(tasks.get("ann", OP).unwrap().unwrap().status, Status::Refused);
    let usage = Usage {
        cost: Some(1200),
        currency: Some("USD".into()),
        ..Usage::default()
    };
    let paid = Scripted {
        ending: gate::scripted::Ending::Answer(Outcome::Finished(usage)),
        ..Scripted::answering("Yes.")
    };
    let mut second = call("openrouter", "unknown", false);
    second.operation = Some("11111111-2222-4333-8444-777777777777".into());
    gate::run_local::<Domains>(&tasks, None, &Open, &paid, second, request(), true)
        .await
        .unwrap();
    let spent = store.read(|db| gate::spent(db, "ann", "openrouter", 0)).unwrap();
    assert_eq!(spent, 1200, "a refused call costs nothing; a confirmed one its cost");
}

#[tokio::test]
async fn stop_during_a_call_cancels_its_receipt() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let slow = Scripted {
        beats: vec![Beat::Text("By".into()), Beat::Wait(Duration::from_secs(30))],
        ..Scripted::answering("")
    };
    let runner = {
        let tasks = Arc::clone(&tasks);
        tokio::spawn(async move {
            gate::run_local::<Domains>(
                &tasks,
                None,
                &Open,
                &slow,
                call("claude", "allowance", false),
                request(),
                true,
            )
            .await
        })
    };
    for _ in 0..100 {
        if receipt(&store).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tasks.cancel("ann", OP).unwrap();
    assert!(matches!(runner.await.unwrap(), Err(Error::Failure("ai_task_stopped"))));
    assert_eq!(receipt(&store), Some(("cancelled".into(), "allowance".into(), None)));
    assert_eq!(tasks.get("ann", OP).unwrap().unwrap().status, Status::Stopped);
}
