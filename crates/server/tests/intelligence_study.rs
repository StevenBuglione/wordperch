#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

mod study {
    mod comparison;
    mod kept;
    mod settings;
}

use std::sync::Arc;
use wordperch_server::Domains;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_core::language::Language;
use wordperch_intelligence::catalog::ModelOption;
use wordperch_intelligence::gate::scripted::Scripted;
use wordperch_intelligence::gate::{self, Call, Choice, Library, Route};
use wordperch_intelligence::rules::study::{StudyHistory, StudyPage, StudyRequest};
use wordperch_intelligence::study::operations::{Operations, Plan, STALE, Save};
use wordperch_intelligence::study::{model, settings, store as kept};
use wordperch_intelligence::tasks::model::TaskProvider;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_intelligence::tasks::wire::{Mode, Wire};
use wordperch_providers::task::{self, Draft, StudyItem, TaskRequest, TaskResult};
use wordperch_store::Error;
use wordperch_store::{DATABASE_FILE, Store, migrations};

const OP: &str = "5eedd200-0000-4000-8000-000000000001";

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
         INSERT INTO library_series(id) VALUES('b1');
         INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1','b1','s','t');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1','c1.xhtml','Mara rose before the bell.','h');",
    )
    .unwrap();
    drop(db);
    (dir, Arc::new(Store::open(&path).unwrap()))
}

fn page(value: Value) -> StudyPage {
    serde_json::from_value(value).unwrap()
}

fn recap() -> StudyRequest {
    StudyRequest {
        operation_id: Some(OP.into()),
        ..StudyRequest::default()
    }
}

fn plan(proof: &str) -> Plan {
    Plan {
        preview: StudyPage::of("recap"),
        edition: "e1".into(),
        proof: proof.into(),
        account: None,
        dispatch: false,
        comparison_allowed: false,
        cost: None,
    }
}

fn stale<T>(result: Result<T, Error>) -> bool {
    matches!(result.err(), Some(Error::Failure(STALE)))
}

#[tokio::test]
async fn a_ticket_runs_once_and_others_wait_for_its_page() {
    let ops = Operations::default();
    let prepared = ops.prepare(("ann", "s1"), "b1", &recap(), &plan("p"), 100).unwrap();
    let shown = prepared.wire(Mode::Full);
    assert_eq!(
        (
            shown["task"].clone(),
            shown["recipient"].clone(),
            shown["destination"].clone(),
            shown["billing"].clone()
        ),
        (json!("recap"), json!("WordPerch"), json!("source"), json!("none"))
    );
    assert_eq!(
        (
            shown["expiresAt"].clone(),
            shown["supportsSaving"].clone(),
            shown["cachedModel"].clone()
        ),
        (json!(220), json!(true), Value::Null)
    );
    let again = ops.prepare(("ann", "s1"), "b1", &recap(), &plan("p"), 101).unwrap();
    assert_eq!(
        again.preparation_id, prepared.preparation_id,
        "the same request is the same ticket"
    );
    assert!(stale(ops.prepare(("ann", "s1"), "b1", &recap(), &plan("other"), 101)));
    assert!(stale(ops.prepare(("ann", "s2"), "b1", &recap(), &plan("p"), 101)));
    assert!(stale(ops.lookup(("ann", "s1"), OP, Some("b1"), Some("wrong"), 101)));
    assert!(ops.lookup(("bob", "s1"), OP, None, None, 101).unwrap().is_none());

    let ticket = ops
        .lookup(("ann", "s1"), OP, Some("b1"), Some(&prepared.preparation_id), 101)
        .unwrap()
        .unwrap();
    assert!(stale(ticket.check_plan("other", false, 101)));
    assert!(ticket.acquire("p", false, 101).unwrap());
    assert!(
        !ticket.acquire("p", false, 101).unwrap(),
        "a second run follows the first"
    );
    let follower = tokio::spawn({
        let ticket = Arc::clone(&ticket);
        async move { ticket.wait().await }
    });
    assert!(stale(ticket.completed(101)), "no page before it is published");
    let published = ticket.publish(102, || Ok(StudyPage::of("recap"))).unwrap();
    assert_eq!(follower.await.unwrap().unwrap(), published);
    assert_eq!(ticket.status(false).status, "completed");
    assert_eq!(ticket.completed(103).unwrap(), published);

    let save = Save {
        operation_id: OP.into(),
        block: 0,
        format: "note".into(),
    };
    assert_eq!(
        ticket
            .save(&save, 103, |previous| Ok(previous.unwrap_or("n1").to_owned()))
            .unwrap(),
        "n1"
    );
    let replayed = ticket.save(&save, 103, |previous| Ok(format!("{previous:?}"))).unwrap();
    assert_eq!(replayed, "Some(\"n1\")", "a replay gets the note it made");
}

#[tokio::test]
async fn cancelled_expired_and_signed_out_tickets_end() {
    let ops = Operations::default();
    ops.prepare(("ann", "s1"), "b1", &recap(), &plan("p"), 100).unwrap();
    let ticket = ops.lookup(("ann", "s1"), OP, None, None, 100).unwrap().unwrap();
    assert!(
        stale(ticket.confirm(Some("guess"), 100)),
        "a wrong token ends the preparation"
    );
    assert_eq!(ticket.status(false).status, "cancelled");
    assert!(stale(ticket.ensure_live(100)));
    assert!(stale(ticket.wait().await));

    let second = StudyRequest {
        operation_id: Some("5eedd200-0000-4000-8000-000000000002".into()),
        ..StudyRequest::default()
    };
    ops.prepare(("ann", "s2"), "b1", &second, &plan("p"), 100).unwrap();
    assert!(
        ops.lookup(("ann", "s2"), "5eedd200-0000-4000-8000-000000000002", None, None, 221)
            .unwrap()
            .is_none()
    );

    for n in 0..64 {
        let id = StudyRequest {
            operation_id: Some(format!("5eedd200-0000-4000-8000-0000000001{n:02}")),
            ..StudyRequest::default()
        };
        let session = if n % 2 == 0 { "s1" } else { "s2" };
        ops.prepare(("ann", session), "b1", &id, &plan("p"), 300).unwrap();
    }
    let busy = ops.prepare(("ann", "s1"), "b1", &recap(), &plan("p"), 300);
    assert!(matches!(busy, Err(Error::Failure("local_provider_busy"))));
    assert_eq!(
        ops.invalidate("ann", None, Some("s1")).len(),
        32,
        "only that session's tickets end"
    );
    assert_eq!(ops.invalidate("ann", Some("other-book"), None).len(), 0);
    assert_eq!(ops.invalidate("ann", Some("b1"), None).len(), 32);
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

    fn evidence(&self, _db: &Connection, _route: &Route) -> Result<(), Error> {
        Ok(())
    }
}

fn call() -> Call {
    Call {
        reader: "ann".into(),
        book: Some("b1".into()),
        task: "recap".into(),
        choice: Choice {
            route: Route {
                id: "claude".into(),
                charge: "allowance".into(),
                paid: false,
                free_terms: false,
                by_use: false,
                provider: TaskProvider {
                    id: "account:claude".into(),
                    label: "Claude".into(),
                    monogram: "C".into(),
                    account: Some("your plan".into()),
                    model: Some("synthetic/a".into()),
                    via: None,
                    free: false,
                    plan: None,
                },
                recipient: "claude".into(),
            },
            model: "synthetic/a".into(),
            preferences: 0,
            book: 0,
            task: "recap".into(),
        },
        operation: Some(OP.into()),
        title: Some("Recap my reading".into()),
        compares: None,
        study: None,
    }
}

#[tokio::test]
async fn a_model_writes_a_grounded_study_set_through_the_gate() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let sources = vec![
        serde_json::from_value(json!({"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}))
            .unwrap(),
    ];
    let request = StudyRequest::default();
    let task = model::task_request("ann", &request, &sources, &[]);
    let set = json!({"items": [
        {"passage": 1, "kind": "Recap", "point": "Mara wakes", "prompt": "", "quote": "Mara rose"},
        {"passage": 1, "kind": "Recap", "point": "Invented", "prompt": "", "quote": "not in the passage"}
    ]})
    .to_string();
    let provider = Scripted::answering(&set);
    let draft = model::draft::<Domains>(
        gate::Local::new(&tasks, None, &Open, &provider, true),
        read,
        call(),
        &task,
    )
    .await
    .unwrap();
    assert_ne!(draft.items.len(), 0);
    assert_eq!(
        (draft.items[0].source, draft.items[0].answer.as_str()),
        (0, "Mara rose")
    );
    assert!(matches!(
        model::study_draft(read, &task, "no JSON"),
        Err(Error::Failure(model::UNAVAILABLE))
    ));
    let off = model::draft::<Domains>(
        gate::Local::new(&tasks, None, &Open, &provider, false),
        read,
        call(),
        &task,
    )
    .await;
    assert!(off.is_err(), "a provider that may not run sends nothing");
}

fn read(task: &TaskRequest, text: &str) -> Option<Draft> {
    wordperch_providers::formats::RouterFormat::of(task)?.draft(text, "")
}

struct Writing;

impl gate::Account<wordperch_store::Sqlite> for Writing {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn gate::Receipt<wordperch_store::Sqlite>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
        Box::pin(async move {
            receipt.sending().await?;
            let study = request.study.clone().unwrap();
            assert_eq!((study.mode.as_str(), request.passages.len()), ("recap", 1));
            let draft = task::check(
                &request,
                Draft::StudySet(vec![StudyItem {
                    passage: 0,
                    kind: "Recap".into(),
                    point: "Mara wakes early.".into(),
                    prompt: String::new(),
                    quote: "Mara rose".into(),
                }]),
            )
            .map_err(|_| Error::Failure(model::UNAVAILABLE))?;
            Ok(TaskResult {
                draft,
                usage: gate::Usage::default(),
            })
        })
    }
}

#[tokio::test]
async fn an_account_writes_a_study_set_as_one_task_with_its_receipt() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let sources = vec![
        serde_json::from_value(json!({"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}))
            .unwrap(),
    ];
    let task = model::task_request("ann", &StudyRequest::default(), &sources, &[]);
    let gated = gate::Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let draft = model::written::<Domains>(&gated, &Writing, call(), task.clone())
        .await
        .unwrap();
    assert_eq!(draft.items.len(), 1);
    assert_eq!(
        (draft.items[0].source, draft.items[0].answer.as_str()),
        (0, "Mara rose")
    );
    let state: String = store
        .read(|db| Ok::<_, Error>(db.query_row("SELECT state FROM ai_operation WHERE id=?", [OP], |r| r.get(0))?))
        .unwrap();
    assert_eq!(state, "completed");
    let gated = gate::Gated { runs: false, ..gated };
    let refused = model::written::<Domains>(&gated, &Writing, call(), task).await;
    assert!(refused.is_err(), "nothing is sent where this process runs no model");
}

struct Failing;

impl gate::Account<wordperch_store::Sqlite> for Failing {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        _request: TaskRequest,
        receipt: &'a dyn gate::Receipt<wordperch_store::Sqlite>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
        Box::pin(async move {
            receipt.sending().await?;
            Err(Error::Failure("openrouter_failed"))
        })
    }
}

#[tokio::test]
async fn a_tickets_receipt_stays_open_for_the_ticket_to_settle() {
    let (_dir, store) = store();
    let tasks = Tasks::new(Arc::clone(&store));
    let sources = vec![
        serde_json::from_value(json!({"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}))
            .unwrap(),
    ];
    let task = model::task_request("ann", &StudyRequest::default(), &sources, &[]);
    let gated = gate::Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let open = |id: &str| -> Option<i64> {
        store
            .read(|db| {
                Ok::<_, Error>(db.query_row("SELECT finished_at FROM ai_operation WHERE id=?", [id], |r| r.get(0))?)
            })
            .unwrap()
    };
    let ops = Operations::default();
    ops.prepare(("ann", "s1"), "b1", &recap(), &plan("p"), 100).unwrap();
    let ticket = ops.lookup(("ann", "s1"), OP, None, None, 100).unwrap().unwrap();
    assert!(!ticket.dispatched());
    let held = Call {
        study: Some(Arc::<wordperch_intelligence::study::operations::Ticket>::clone(&ticket)),
        ..call()
    };
    model::written::<Domains>(&gated, &Writing, held, task.clone())
        .await
        .unwrap();
    assert!(ticket.dispatched(), "marked sent as its receipt was written");
    assert_eq!(open(OP), None, "an answered ticket's receipt waits for its page");

    let second = "5eedd200-0000-4000-8000-000000000002";
    let failed = Call {
        operation: Some(second.into()),
        study: Some(ticket),
        ..call()
    };
    assert!(
        model::written::<Domains>(&gated, &Failing, failed, task.clone())
            .await
            .is_err()
    );
    assert_eq!(
        open(second),
        None,
        "a failed ticket's receipt is the ticket's to settle"
    );

    let third = "5eedd200-0000-4000-8000-000000000003";
    let plain = Call {
        operation: Some(third.into()),
        ..call()
    };
    assert!(model::written::<Domains>(&gated, &Failing, plain, task).await.is_err());
    assert!(open(third).is_some(), "without a ticket the gate settles it");
}

struct Streaming;

impl gate::Account<wordperch_store::Sqlite> for Streaming {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn gate::Receipt<wordperch_store::Sqlite>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
        Box::pin(async move {
            receipt.sending().await?;
            let item = |quote: &str| StudyItem {
                passage: 0,
                kind: "Recap".into(),
                point: "Mara wakes early.".into(),
                prompt: String::new(),
                quote: quote.into(),
            };
            let progress = request.progress.clone().unwrap();
            progress(&Draft::StudySet(vec![item("not in the passage")]));
            progress(&Draft::StudySet(vec![item("Mara rose")]));
            let draft = task::check(&request, Draft::StudySet(vec![item("Mara rose")]))
                .map_err(|_| Error::Failure(model::UNAVAILABLE))?;
            Ok(TaskResult {
                draft,
                usage: gate::Usage::default(),
            })
        })
    }
}

#[tokio::test]
async fn an_accounts_partial_sets_reach_the_page_grounded() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let sources = vec![
        serde_json::from_value(json!({"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}))
            .unwrap(),
    ];
    let mut task = model::task_request("ann", &StudyRequest::default(), &sources, &[]);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (grounding, kept) = (task.clone(), Arc::clone(&seen));
    task.progress = Some(Arc::new(move |draft: &Draft| {
        if let Some(partial) = model::partial(&grounding, draft) {
            kept.lock().unwrap().push(partial);
        }
    }));
    let gated = gate::Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let draft = model::written::<Domains>(&gated, &Streaming, call(), task)
        .await
        .unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1], draft);
}
