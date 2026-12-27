use crate::*;

fn no_accounts() -> SharedAccounts {
    Arc::new(|_: &Connection| Ok(ReaderAccounts::default()))
}

fn new_thread(mode: &str, choice: Option<&str>) -> NewThread {
    NewThread {
        mode: mode.into(),
        book: None,
        project: None,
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
    assert_eq!(
        made.choice,
        Some(ModelChoice::account("account:openrouter")),
        "a missing account is never taken for another one or forgotten"
    );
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
                depends: Vec::new(),
                drew_on: Vec::new(),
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

#[tokio::test]
async fn a_message_past_the_longest_is_refused_and_one_at_it_is_kept_whole() {
    let (_dir, store) = store();
    let threads = Arc::new(Threads::new(Tasks::new(Arc::clone(&store))));
    let accounts = no_accounts();
    let new = new_thread("ask", Some("account:openrouter"));
    threads.create("ann", &new, None, "t1", accounts.as_ref()).unwrap();
    let answerer: Answerer = Arc::new(|_question| {
        Box::pin(async {
            Ok(Answer {
                parts: vec![Part::Text { text: "Read.".into() }],
                scope: None,
                line: None,
                depends: Vec::new(),
                drew_on: Vec::new(),
            })
        })
    });
    let post = |letters: usize| {
        let message = Outgoing {
            text: "é".repeat(letters),
            operation_id: OP.into(),
            context: vec![],
            choice: Some(ModelChoice::account("account:openrouter")),
        };
        threads.send("ann", "t1", &message, &accounts, Arc::clone(&answerer))
    };
    assert!(matches!(post(12_001), Err(Error::Failure("ai_message_too_long"))));
    let kept = post(12_000).unwrap();
    assert_eq!(
        kept.message.parts,
        [Part::Text {
            text: "é".repeat(12_000)
        }]
    );
}
