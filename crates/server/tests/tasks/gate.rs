use crate::*;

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
