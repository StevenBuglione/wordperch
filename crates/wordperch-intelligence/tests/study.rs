//! Study's tickets, records, saved paragraphs, settings and model step on the real schema, with a scripted
//! provider: nothing is sent anywhere. Kotlin's `StudyOperationsTest`, `ReadingStudyTest` and the study checks in
//! `LibraryIntelligenceTest` are the reference.

#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::sync::Arc;

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_accounts::Error;
use wordperch_domain::intelligence::study::{StudyHistory, StudyPage, StudyRequest};
use wordperch_intelligence::catalog::ModelOption;
use wordperch_intelligence::gate::scripted::Scripted;
use wordperch_intelligence::gate::{self, Call, Choice, Library, Route};
use wordperch_intelligence::providers::task::{self, Draft, StudyItem, TaskRequest, TaskResult};
use wordperch_intelligence::study::operations::{Operations, Plan, STALE, Save};
use wordperch_intelligence::study::{model, settings, store as kept};
use wordperch_intelligence::tasks::model::TaskProvider;
use wordperch_intelligence::tasks::store::Tasks;
use wordperch_intelligence::tasks::wire::{Mode, Wire};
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
    let prepared = ops.prepare("ann", "s1", "b1", &recap(), &plan("p"), 100).unwrap();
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
    let again = ops.prepare("ann", "s1", "b1", &recap(), &plan("p"), 101).unwrap();
    assert_eq!(
        again.preparation_id, prepared.preparation_id,
        "the same request is the same ticket"
    );
    assert!(stale(ops.prepare("ann", "s1", "b1", &recap(), &plan("other"), 101)));
    assert!(stale(ops.prepare("ann", "s2", "b1", &recap(), &plan("p"), 101)));
    assert!(stale(ops.lookup("ann", "s1", OP, Some("b1"), Some("wrong"), 101)));
    assert!(ops.lookup("bob", "s1", OP, None, None, 101).unwrap().is_none());

    let ticket = ops
        .lookup("ann", "s1", OP, Some("b1"), Some(&prepared.preparation_id), 101)
        .unwrap()
        .unwrap();
    assert!(stale(ticket.check_plan("other", false, 101)));
    assert!(ticket.acquire("p", false, 101).unwrap());
    assert!(
        !ticket.acquire("p", false, 101).unwrap(),
        "a second run follows the first"
    );
    let follower = tokio::spawn({
        let ticket = ticket.clone();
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
    ops.prepare("ann", "s1", "b1", &recap(), &plan("p"), 100).unwrap();
    let ticket = ops.lookup("ann", "s1", OP, None, None, 100).unwrap().unwrap();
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
    ops.prepare("ann", "s2", "b1", &second, &plan("p"), 100).unwrap();
    assert!(
        ops.lookup("ann", "s2", "5eedd200-0000-4000-8000-000000000002", None, None, 221)
            .unwrap()
            .is_none()
    );

    for n in 0..64 {
        let id = StudyRequest {
            operation_id: Some(format!("5eedd200-0000-4000-8000-0000000001{n:02}")),
            ..StudyRequest::default()
        };
        ops.prepare("ann", if n % 2 == 0 { "s1" } else { "s2" }, "b1", &id, &plan("p"), 300)
            .unwrap();
    }
    let busy = ops.prepare("ann", "s1", "b1", &recap(), &plan("p"), 300);
    assert!(matches!(busy, Err(Error::Failure("local_provider_busy"))));
    assert_eq!(
        ops.invalidate("ann", None, Some("s1")).len(),
        32,
        "only that session's tickets end"
    );
    assert_eq!(ops.invalidate("ann", Some("other-book"), None).len(), 0);
    assert_eq!(ops.invalidate("ann", Some("b1"), None).len(), 32);
}

#[test]
fn a_finished_round_keeps_its_grades_on_its_tickets() {
    let ops = Operations::default();
    let quiz = StudyRequest {
        mode: "quiz".into(),
        ..recap()
    };
    ops.prepare("ann", "s1", "b1", &quiz, &plan("p"), 100).unwrap();
    let ticket = ops.lookup("ann", "s1", OP, None, None, 100).unwrap().unwrap();
    assert!(ticket.acquire("p", false, 100).unwrap());
    let round = page(json!({"mode": "quiz", "session": "r1"}));
    ticket.publish(100, || Ok(round.clone())).unwrap();
    let mut done = round.clone();
    done.results = vec![];
    ops.finish_quiz("ann", "b1", "e1", &done, 100);
    assert_eq!(ticket.final_grades(), None, "a round with no questions keeps nothing");
    let graded = page(json!({
        "mode": "progress", "upTo": 1, "session": "r1", "results": [true],
        "sources": [{"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}],
        "questions": [{"kind": "Recall", "prompt": "Who rose?", "options": ["Mara"], "correct": [0], "source": 0, "why": "Mara rose"}]
    }));
    ops.finish_quiz("ann", "b1", "e1", &graded, 100);
    assert_eq!(ticket.final_grades(), Some(vec![true]));
    assert_eq!(
        ops.seal(&["a"]),
        wordperch_intelligence::assistant::offer::seal(&["a"]),
        "tickets and X-Ray's offers share one key"
    );
    assert_eq!(ops.seal(&["a"]), ops.seal(&["a"]));
}

#[test]
fn the_quiz_record_is_kept_and_completing_it_is_an_event() {
    let (_dir, store) = store();
    store
        .write(|tx| {
            assert_eq!(kept::load(tx, "ann", "b1", "e1")?, StudyHistory::default());
            let history = StudyHistory {
                revision: 3,
                last_session: Some("r1".into()),
                ..StudyHistory::default()
            };
            kept::save(tx, "ann", "b1", "e1", &history)?;
            assert_eq!(kept::load(tx, "ann", "b1", "e1")?, history);
            assert_eq!(kept::load(tx, "ann", "b1", "other")?, StudyHistory::default());
            let state: String = tx.query_row("SELECT state FROM reader_study", [], |r| r.get(0))?;
            assert_eq!(state, r#"{"revision":3,"lastSession":"r1"}"#);
            tx.execute(
                "INSERT INTO automation(id, principal_id, target, label, events, config, created_at, updated_at)
                 VALUES('a1','ann','markdown','Quiz','[\"quiz.completed\"]','{}',1,1)",
                [],
            )?;
            let round = page(json!({"mode": "progress", "results": [true, false]}));
            kept::quiz_completed(tx, "ann", "r1", "b1", &round, 9)?;
            kept::quiz_completed(tx, "ann", "r1", "b1", &round, 10)?;
            let (kind, data, count): (String, String, i64) = tx.query_row(
                "SELECT kind, data, (SELECT count(*) FROM automation_event) FROM automation_event",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            assert_eq!((kind.as_str(), count), ("quiz.completed", 1), "one event per round");
            assert_eq!(data, r#"{"correct":1,"total":0}"#);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_paragraph_is_kept_once_as_a_note_or_a_card() {
    let (_dir, store) = store();
    let explained = page(json!({
        "mode": "explain", "upTo": 1,
        "sources": [{"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}],
        "blocks": [{"kind": "Meaning", "sources": [0], "text": "She wakes early.", "ai": true},
                   {"kind": "Meaning", "sources": [0], "text": "From the passage.", "ai": false}]
    }));
    let at = kept::Kept {
        reader: "ann",
        book: "b1",
        edition: "e1",
    };
    let save = |block: i32, format: &str| Save {
        operation_id: OP.into(),
        block,
        format: format.into(),
    };
    store
        .write(|tx| {
            let note = kept::save_paragraph(tx, &at, &explained, &save(0, "note"), None, 5)?;
            let body: String = tx.query_row("SELECT body FROM reader_note WHERE id=?", [&note], |r| r.get(0))?;
            assert_eq!(body, "She wakes early.\n\n#explanation");
            assert_eq!(
                kept::save_paragraph(tx, &at, &explained, &save(0, "note"), None, 6)?,
                note,
                "the same note"
            );
            assert_eq!(
                kept::save_paragraph(tx, &at, &explained, &save(0, "note"), Some(&note), 6)?,
                note
            );
            let card = kept::save_paragraph(tx, &at, &explained, &save(0, "card"), None, 7)?;
            let body: String = tx.query_row("SELECT body FROM reader_note WHERE id=?", [&card], |r| r.get(0))?;
            assert_eq!(
                body,
                "What does this passage mean?\n“Mara rose”\n\nShe wakes early.\n\n#flashcard"
            );
            for refused in [save(1, "note"), save(0, "pdf"), save(7, "note"), save(-1, "note")] {
                assert!(stale(kept::save_paragraph(tx, &at, &explained, &refused, None, 8)));
            }
            let moved = kept::Kept { edition: "e2", ..at };
            assert!(stale(kept::save_paragraph(
                tx,
                &moved,
                &explained,
                &save(0, "note"),
                None,
                8
            )));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn settings_offer_the_passages_the_servers_choice_and_qualified_accounts() {
    let (_dir, store) = store();
    let option = |id: &str, destination: &str, billing: &str, status: &str| ModelOption {
        id: id.into(),
        label: "synthetic/a".into(),
        service: "Synthetic".into(),
        destination: destination.into(),
        tasks: ["ask", "explain", "quiz", "recap", "word", "xray"]
            .map(String::from)
            .to_vec(),
        status: status.into(),
        billing: billing.into(),
    };
    let none: &[ModelOption] = &[];
    let models = [
        option("account:openrouter", "openrouter", "personal-credits", "ready"),
        option("account:claude", "anthropic", "claude-plan", "ready"),
        option("account:codex", "openai", "chatgpt-plan", "needs_sign_in"),
    ];
    store
        .write(|tx| {
            let state = settings::state(tx, "ann", false, Some("b1"), &models, 50)?;
            let keys: Vec<&str> = state.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(
                keys,
                [
                    "revision",
                    "settings",
                    "models",
                    "recent",
                    "localState",
                    "bookPrivate",
                    "bookRevision",
                    "automaticModelId",
                    "reviews",
                    "usage"
                ]
            );
            assert_eq!(
                (state["revision"].clone(), state["localState"].clone()),
                (json!(0), json!("unconfigured"))
            );
            let change = |revision: i64, settings: Value| -> settings::Change {
                serde_json::from_value(json!({"revision": revision, "settings": settings})).unwrap()
            };
            settings::update(
                tx,
                "ann",
                &change(0, json!({"defaultModel": "source", "tasks": {"quiz": "auto"}})),
                none,
                50,
            )?;
            let shown = settings::state(tx, "ann", false, None, none, 50)?;
            assert_eq!(shown["revision"], 1);
            assert_eq!(shown["settings"]["defaultModel"], "source");
            assert_eq!(shown["settings"]["tasks"], json!({"quiz": "auto"}));
            let refused = |revision: i64, body: Value, code: &str| {
                let result = settings::update(tx, "ann", &change(revision, body), &models, 50);
                assert!(matches!(result, Err(Error::Failure(c)) if c == code), "{code}");
            };
            refused(0, json!({}), "intelligence_conflict");
            refused(1, json!({"defaultModel": "ollama:synthetic"}), "invalid_preferences");
            refused(1, json!({"localOnly": false}), "invalid_preferences");
            refused(1, json!({"tasks": {"summary": "auto"}}), "invalid_preferences");
            refused(1, json!({"favorites": ["auto"]}), "invalid_preferences");
            // An account is never the default, and only on a path qualified for the task while it is connected.
            refused(1, json!({"defaultModel": "account:openrouter"}), "invalid_preferences");
            refused(1, json!({"tasks": {"quiz": "account:claude"}}), "invalid_preferences");
            refused(1, json!({"tasks": {"explain": "account:codex"}}), "invalid_preferences");
            let chosen = json!({"tasks": {"quiz": "account:openrouter"}, "favorites": ["account:openrouter"]});
            settings::update(tx, "ann", &change(1, chosen.clone()), &models, 50)?;
            // A slot keeps an account that is gone, but it can't be copied to another task.
            let kept = json!({"tasks": {"quiz": "account:openrouter"}, "favorites": ["account:openrouter"]});
            settings::update(tx, "ann", &change(2, kept), none, 50)?;
            let copied = json!({"tasks": {"quiz": "account:openrouter", "ask": "account:openrouter"}});
            assert!(settings::update(tx, "ann", &change(3, copied), none, 50).is_err());
            settings::update(
                tx,
                "ann",
                &change(3, json!({"openRouterFreeAcceptedAt": 1})),
                none,
                2_000_000_000,
            )?;
            let accepted = settings::state(tx, "ann", true, None, &models[..1], 80)?;
            assert_eq!(
                accepted["settings"]["openRouterFreeAcceptedAt"], 2_000_000_000_i64,
                "the server's time, not the device's"
            );
            assert_eq!(
                (accepted["recent"].clone(), accepted["usage"].clone()),
                (json!([]), Value::Null)
            );
            assert_eq!(
                accepted["models"],
                json!([{"id": "account:openrouter", "label": "synthetic/a", "service": "Synthetic",
                        "destination": "openrouter", "tasks": ["ask", "explain", "quiz", "recap", "word", "xray"],
                        "status": "ready", "billing": "personal-credits"}])
            );
            Ok::<_, Error>(())
        })
        .unwrap();
}

struct Open;

impl Library for Open {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, Error>> + Send + 'a>> {
        Box::pin(async { Ok("The Lantern".to_owned()) })
    }

    fn evidence(&self, _db: &Connection) -> Result<(), Error> {
        Ok(())
    }
}

fn call() -> Call {
    Call {
        reader: "ann".into(),
        book: "b1".into(),
        task: "recap".into(),
        choice: Choice {
            route: Route {
                id: "claude".into(),
                charge: "allowance".into(),
                paid: false,
                free_terms: false,
                provider: TaskProvider {
                    id: "account:claude".into(),
                    label: "Claude".into(),
                    monogram: "C".into(),
                    account: Some("your plan".into()),
                    model: Some("synthetic/a".into()),
                    via: None,
                    free: false,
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
    let draft = model::draft(&tasks, None, &Open, &provider, call(), &task, true)
        .await
        .unwrap();
    assert_ne!(draft.items.len(), 0);
    assert_eq!(
        (draft.items[0].source, draft.items[0].answer.as_str()),
        (0, "Mara rose")
    );
    assert!(matches!(
        model::study_draft(&task, "no JSON"),
        Err(Error::Failure(model::UNAVAILABLE))
    ));
    let off = model::draft(&tasks, None, &Open, &provider, call(), &task, false).await;
    assert!(off.is_err(), "a provider that may not run sends nothing");
}

/// A reader's account that writes one study item over the first passage once its receipt lets it send.
struct Writing;

impl gate::Account for Writing {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn gate::Receipt,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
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
    let tasks = Tasks::new(store.clone());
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
    let draft = model::written(&gated, &Writing, call(), task.clone()).await.unwrap();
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
    let refused = model::written(&gated, &Writing, call(), task).await;
    assert!(refused.is_err(), "nothing is sent where this process runs no model");
}

/// A reader's account that sends, then fails.
struct Failing;

impl gate::Account for Failing {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        _request: TaskRequest,
        receipt: &'a dyn gate::Receipt,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
        Box::pin(async move {
            receipt.sending().await?;
            Err(Error::Failure("openrouter_failed"))
        })
    }
}

/// Kotlin's `dispatchLocal` with a ticket: the ticket is marked sent as the receipt is written, and the receipt
/// stays open after the call, answered or failed, for the ticket to settle when its page is kept or its run fails.
#[tokio::test]
async fn a_tickets_receipt_stays_open_for_the_ticket_to_settle() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store.clone());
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
    ops.prepare("ann", "s1", "b1", &recap(), &plan("p"), 100).unwrap();
    let ticket = ops.lookup("ann", "s1", OP, None, None, 100).unwrap().unwrap();
    assert!(!ticket.dispatched());
    let held = Call {
        study: Some(ticket.clone()),
        ..call()
    };
    model::written(&gated, &Writing, held, task.clone()).await.unwrap();
    assert!(ticket.dispatched(), "marked sent as its receipt was written");
    assert_eq!(open(OP), None, "an answered ticket's receipt waits for its page");

    let second = "5eedd200-0000-4000-8000-000000000002";
    let failed = Call {
        operation: Some(second.into()),
        study: Some(ticket),
        ..call()
    };
    assert!(model::written(&gated, &Failing, failed, task.clone()).await.is_err());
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
    assert!(model::written(&gated, &Failing, plain, task).await.is_err());
    assert!(open(third).is_some(), "without a ticket the gate settles it");
}

/// A reader's account that reports its study set as it writes it, twice, then finishes it.
struct Streaming;

impl gate::Account for Streaming {
    fn run<'a>(
        &'a self,
        _reader: &'a str,
        request: TaskRequest,
        receipt: &'a dyn gate::Receipt,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<TaskResult, Error>> + Send + 'a>> {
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

/// Kotlin's `ContractTasks.study` `progress`: what the account reports as it writes reaches the caller through the
/// gate, each grounded as the whole set is.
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
    let (grounding, kept) = (task.clone(), seen.clone());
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
    let draft = model::written(&gated, &Streaming, call(), task).await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1], draft);
}

/// A paid OpenRouter route, as a comparison on the reader's own credits runs it.
fn paid(call: Call) -> Call {
    let mut call = call;
    call.choice.route.id = "openrouter".into();
    call.choice.route.charge = "unknown".into();
    call.choice.route.paid = true;
    call.choice.route.provider.id = "account:openrouter".into();
    call
}

/// Kotlin's comparisons (#67), now run by Rust (S9): a paid comparison is priced against what its first answer cost,
/// goes only once its cost is confirmed on its ticket, and its receipt names the answer it is compared with.
#[tokio::test]
async fn a_comparison_is_priced_confirmed_and_named_on_its_receipt() {
    let (_dir, store) = store();
    let now = wordperch_accounts::now();
    store
        .write(|tx| {
            tx.execute_batch(&format!(
                "INSERT INTO reader_spend_consent(principal_id, provider, per_task, daily, currency, accepted_at, revision)
                 VALUES('ann','openrouter',50000,200000,'USD',1,1);
                 INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at,
                   finished_at, provider, charge, cost, currency)
                 VALUES('ann','{OP}','b1','recap','synthetic/a','openrouter','completed',{now},{now},'openrouter',
                   'confirmed',10000,'USD');"
            ))?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let cost = store
        .read(|db| gate::quote(db, "ann", "openrouter", "recap", now - gate::DAY, OP))
        .unwrap();
    assert_eq!(
        (cost.currency.as_deref(), cost.estimate, cost.ceiling),
        (Some("USD"), Some(10000), Some(40000)),
        "the first answer's cost comes off the bound"
    );
    assert!(gate::consent_required("openrouter") && !gate::consent_required("claude"));

    let account = wordperch_intelligence::study::operations::Account {
        choice: paid(call()).choice,
        payer: "personal-credits".into(),
        label: "OpenRouter".into(),
    };
    let first = Plan {
        account: Some(account.clone()),
        dispatch: true,
        comparison_allowed: true,
        ..plan("p")
    };
    let ops = Operations::default();
    ops.prepare("ann", "s1", "b1", &recap(), &first, 100).unwrap();
    let second_id = "5eedd200-0000-4000-8000-000000000002";
    let again = StudyRequest {
        operation_id: Some(second_id.into()),
        compare_to: Some(OP.into()),
        choice: Some("account:claude".into()),
        ..recap()
    };
    let second = Plan {
        account: Some(account),
        dispatch: true,
        cost: Some(cost),
        ..plan("q")
    };
    let prepared = ops.prepare("ann", "s1", "b1", &again, &second, 100).unwrap();
    let token = prepared
        .confirmation
        .clone()
        .expect("a paid comparison asks to confirm its cost");
    let ticket = ops.lookup("ann", "s1", second_id, None, None, 100).unwrap().unwrap();

    let tasks = Tasks::new(store.clone());
    let gated = gate::Gated {
        tasks: &tasks,
        current: None,
        link: None,
        library: &Open,
        runs: true,
    };
    let sources = vec![
        serde_json::from_value(json!({"chapter": 1, "href": "c1.xhtml", "start": 0, "end": 9, "quote": "Mara rose"}))
            .unwrap(),
    ];
    let task = model::task_request("ann", &again, &sources, &[]);
    let comparing = |confirmed: bool| Call {
        operation: Some(second_id.into()),
        compares: Some((
            OP.into(),
            gate::Ticket {
                needs_confirmation: ticket.needs_confirmation(),
                confirmed,
            },
        )),
        study: Some(ticket.clone()),
        ..paid(call())
    };
    let unconfirmed = model::written(&gated, &Writing, comparing(false), task.clone()).await;
    assert!(matches!(
        unconfirmed,
        Err(Error::Failure("intelligence_confirmation_required"))
    ));
    assert!(!ticket.dispatched(), "nothing was sent");

    ticket.confirm(Some(&token), 100).unwrap();
    assert!(ticket.confirmed());
    model::written(&gated, &Writing, comparing(true), task).await.unwrap();
    let named: Option<String> = store
        .read(|db| {
            Ok::<_, Error>(
                db.query_row("SELECT compares FROM ai_operation WHERE id=?", [second_id], |r| {
                    r.get(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(named.as_deref(), Some(OP));
}
