use crate::*;

fn paid(call: Call) -> Call {
    let mut call = call;
    call.choice.route.id = "openrouter".into();
    call.choice.route.charge = "unknown".into();
    call.choice.route.paid = true;
    call.choice.route.provider.id = "account:openrouter".into();
    call
}

const SECOND: &str = "5eedd200-0000-4000-8000-000000000002";

fn a_paid_first_answer(store: &Store, now: i64) {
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
}

fn comparison() -> StudyRequest {
    StudyRequest {
        operation_id: Some(SECOND.into()),
        compare_to: Some(OP.into()),
        choice: Some("account:claude".into()),
        ..recap()
    }
}

fn a_priced_comparison(
    cost: wordperch_intelligence::study::operations::StudyCost,
) -> (String, Arc<wordperch_intelligence::study::operations::Ticket>) {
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
    ops.prepare(("ann", "s1"), "b1", &recap(), &first, 100).unwrap();
    let second = Plan {
        account: Some(account),
        dispatch: true,
        cost: Some(cost),
        ..plan("q")
    };
    let prepared = ops.prepare(("ann", "s1"), "b1", &comparison(), &second, 100).unwrap();
    let token = prepared
        .confirmation
        .clone()
        .ok_or("a paid comparison asks to confirm its cost")
        .unwrap();
    let ticket = ops.lookup(("ann", "s1"), SECOND, None, None, 100).unwrap().unwrap();
    (token, ticket)
}

#[tokio::test]
async fn a_comparison_is_priced_confirmed_and_named_on_its_receipt() {
    let (_dir, store) = store();
    let now = wordperch_store::now();
    a_paid_first_answer(&store, now);
    let cost = store
        .read(|db| gate::quote(db, "ann", "openrouter", "recap", now - gate::DAY, OP))
        .unwrap();
    assert_eq!(
        (cost.currency.as_deref(), cost.estimate, cost.ceiling),
        (Some("USD"), Some(10000), Some(40000)),
        "the first answer's cost comes off the bound"
    );
    assert!(gate::consent_required("openrouter") && !gate::consent_required("claude"));
    let (token, ticket) = a_priced_comparison(cost);

    let tasks = Tasks::new(Arc::clone(&store));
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
    let task = model::task_request("ann", &comparison(), &sources, &[]);
    let comparing = |confirmed: bool| Call {
        operation: Some(SECOND.into()),
        compares: Some((
            OP.into(),
            gate::Ticket {
                needs_confirmation: ticket.needs_confirmation(),
                confirmed,
            },
        )),
        study: Some(Arc::<wordperch_intelligence::study::operations::Ticket>::clone(&ticket)),
        ..paid(call())
    };
    let unconfirmed = model::written::<Domains>(&gated, &Writing, comparing(false), task.clone()).await;
    assert!(matches!(
        unconfirmed,
        Err(Error::Failure("intelligence_confirmation_required"))
    ));
    assert!(!ticket.dispatched(), "nothing was sent");

    ticket.confirm(Some(&token), 100).unwrap();
    assert!(ticket.confirmed());
    model::written::<Domains>(&gated, &Writing, comparing(true), task)
        .await
        .unwrap();
    let named: Option<String> = store
        .read(|db| {
            Ok::<_, Error>(db.query_row("SELECT compares FROM ai_operation WHERE id=?", [SECOND], |r| r.get(0))?)
        })
        .unwrap();
    assert_eq!(named.as_deref(), Some(OP));
}

#[tokio::test]
async fn a_comparison_whose_model_or_book_changed_is_not_sent_and_keeps_the_first_answer() {
    for changed in [
        "INSERT INTO ai_preference(principal_id, revision, settings) VALUES('ann',1,'{}')",
        "INSERT INTO ai_book_policy(principal_id, book_id, private, revision) VALUES('ann','b1',1,1)",
    ] {
        let (_dir, store) = store();
        let now = wordperch_store::now();
        a_paid_first_answer(&store, now);
        let cost = store
            .read(|db| gate::quote(db, "ann", "openrouter", "recap", now - gate::DAY, OP))
            .unwrap();
        let (token, ticket) = a_priced_comparison(cost);
        ticket.confirm(Some(&token), 100).unwrap();
        store.write(|tx| Ok::<_, Error>(tx.execute_batch(changed)?)).unwrap();

        let tasks = Tasks::new(Arc::clone(&store));
        let gated = gate::Gated {
            tasks: &tasks,
            current: None,
            link: None,
            library: &Open,
            runs: true,
        };
        let task = model::task_request("ann", &comparison(), &[], &[]);
        let second = Call {
            operation: Some(SECOND.into()),
            compares: Some((
                OP.into(),
                gate::Ticket {
                    needs_confirmation: true,
                    confirmed: true,
                },
            )),
            study: Some(Arc::<wordperch_intelligence::study::operations::Ticket>::clone(&ticket)),
            ..paid(call())
        };
        let refused = model::written::<Domains>(&gated, &Writing, second, task).await;
        assert!(
            matches!(refused, Err(Error::Failure("provider_grant_required"))),
            "{changed}"
        );
        assert!(!ticket.dispatched(), "{changed}");
        let (first, spent): (String, i64) = store
            .read(|db| {
                Ok::<_, Error>(db.query_row(
                    "SELECT (SELECT state FROM ai_operation WHERE id=?1),
                        (SELECT coalesce(sum(cost),0) FROM ai_operation WHERE id=?2)",
                    [OP, SECOND],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!((first.as_str(), spent), ("completed", 0), "{changed}");
    }
}
