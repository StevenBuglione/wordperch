#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

mod tasks {
    mod gate;
    mod threads;
}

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
            | Event::Marked(_)
            | Event::Thread(_)
            | Event::Message(_)
            | Event::Space(_)
            | Event::Notebook { .. } => "other",
        });
    }
    assert_eq!(kinds, ["step", "task", "text", "task"]);
}

async fn idle() -> Result<(), Error> {
    tokio::time::sleep(Duration::from_secs(30)).await;
    Ok(())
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
        tokio::spawn(async move { tasks.run(&handle, idle()).await })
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
    handle.reasoning("  Thinking  ", true);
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

struct Open;

impl Library<wordperch_store::Sqlite> for Open {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<String, Error>> + Send + 'a>> {
        Box::pin(async { Ok("The Lantern".to_owned()) })
    }

    fn evidence(&self, _db: &Connection, _route: &wordperch_intelligence_api::gate::Route) -> Result<(), Error> {
        Ok(())
    }
}
