use crate::*;

static NULL: Value = Value::Null;

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value.pointer(pointer).unwrap_or(&NULL)
}

fn option(id: &str, destination: &str, billing: &str, status: &str) -> ModelOption {
    ModelOption {
        id: id.into(),
        label: "synthetic/a".into(),
        service: "Synthetic".into(),
        destination: destination.into(),
        tasks: ["ask", "explain", "quiz", "recap", "word", "xray"]
            .map(String::from)
            .to_vec(),
        status: status.into(),
        billing: billing.into(),
    }
}

fn change(revision: i64, settings: &Value) -> settings::Change {
    serde_json::from_value(json!({"revision": revision, "settings": settings})).unwrap()
}

fn a_new_reader_sees_every_section(tx: &Connection, models: &[ModelOption]) -> Result<(), Error> {
    let state = settings::state::<Domains>(tx, "ann", false, Some("b1"), models, 50)?;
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
        (at(&state, "/revision").clone(), at(&state, "/localState").clone()),
        (json!(0), json!("unconfigured"))
    );
    Ok(())
}

fn a_change_is_kept_and_shown(tx: &Connection, none: &[ModelOption]) -> Result<(), Error> {
    settings::update(
        tx,
        "ann",
        &change(0, &json!({"defaultModel": "source", "tasks": {"quiz": "auto"}})),
        none,
        50,
    )?;
    let shown = settings::state::<Domains>(tx, "ann", false, None, none, 50)?;
    assert_eq!(at(&shown, "/revision"), 1);
    assert_eq!(at(&shown, "/settings/defaultModel"), "source");
    assert_eq!(*at(&shown, "/settings/tasks"), json!({"quiz": "auto"}));
    Ok(())
}

fn unqualified_choices_are_refused(tx: &Connection, models: &[ModelOption]) {
    let refused = |revision: i64, body: Value, code: &str| {
        let result = settings::update(tx, "ann", &change(revision, &body), models, 50);
        assert!(matches!(result, Err(Error::Failure(c)) if c == code), "{code}");
    };
    refused(0, json!({}), "intelligence_conflict");
    refused(1, json!({"defaultModel": "ollama:synthetic"}), "invalid_preferences");
    refused(1, json!({"localOnly": false}), "invalid_preferences");
    refused(1, json!({"tasks": {"summary": "auto"}}), "invalid_preferences");
    refused(1, json!({"favorites": ["auto"]}), "invalid_preferences");
    refused(1, json!({"defaultModel": "account:codex"}), "invalid_preferences");
    refused(1, json!({"tasks": {"quiz": "account:codex"}}), "invalid_preferences");
    refused(1, json!({"tasks": {"explain": "account:codex"}}), "invalid_preferences");
}

fn a_qualified_account_is_kept_once_chosen(
    tx: &Connection,
    models: &[ModelOption],
    none: &[ModelOption],
) -> Result<(), Error> {
    let chosen = json!({"tasks": {"quiz": "account:openrouter"}, "favorites": ["account:openrouter"]});
    settings::update(tx, "ann", &change(1, &chosen), models, 50)?;
    let kept = json!({"tasks": {"quiz": "account:openrouter"}, "favorites": ["account:openrouter"]});
    settings::update(tx, "ann", &change(2, &kept), none, 50)?;
    let copied = json!({"tasks": {"quiz": "account:openrouter", "ask": "account:openrouter"}});
    assert!(settings::update(tx, "ann", &change(3, &copied), none, 50).is_err());
    Ok(())
}

fn acceptance_takes_the_servers_time(
    tx: &Connection,
    models: &[ModelOption],
    none: &[ModelOption],
) -> Result<(), Error> {
    settings::update(
        tx,
        "ann",
        &change(3, &json!({"openRouterFreeAcceptedAt": 1})),
        none,
        2_000_000_000,
    )?;
    let accepted = settings::state::<Domains>(tx, "ann", true, None, models.get(..1).unwrap(), 80)?;
    assert_eq!(
        at(&accepted, "/settings/openRouterFreeAcceptedAt"),
        2_000_000_000_i64,
        "the server's time, not the device's"
    );
    assert_eq!(
        (at(&accepted, "/recent").clone(), at(&accepted, "/usage").clone()),
        (json!([]), Value::Null)
    );
    assert_eq!(
        *at(&accepted, "/models"),
        json!([{"id": "account:openrouter", "label": "synthetic/a", "service": "Synthetic",
                "destination": "openrouter", "tasks": ["ask", "explain", "quiz", "recap", "word", "xray"],
                "status": "ready", "billing": "personal-credits"}])
    );
    Ok(())
}

#[test]
fn notes_are_kept_until_the_reader_says_no_and_an_older_app_does_not_undo_it() {
    let (_dir, store) = store();
    let keeps = |tx: &Connection| -> Result<Value, Error> {
        let state = settings::state::<Domains>(tx, "ann", false, None, &[], 50)?;
        Ok(at(&state, "/settings/keepNotes").clone())
    };
    store
        .write(|tx| {
            assert_eq!(keeps(tx)?, true, "on unless the reader says otherwise");
            settings::update(tx, "ann", &change(0, &json!({"keepNotes": false})), &[], 50)?;
            assert_eq!(keeps(tx)?, false);
            settings::update(tx, "ann", &change(1, &json!({"defaultModel": "source"})), &[], 50)?;
            assert_eq!(keeps(tx)?, false, "an app that doesn't know the choice leaves it alone");
            settings::update(tx, "ann", &change(2, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(keeps(tx)?, true);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn chapter_questions_wait_until_they_are_chosen_and_the_server_can_stop_them() {
    use wordperch_intelligence_api::preferences::PreferencesCalls as _;
    let (_dir, store) = store();
    let asks = |tx: &Connection| -> Result<Value, Error> {
        let state = settings::state::<Domains>(tx, "ann", false, None, &[], 50)?;
        Ok(at(&state, "/settings/askAboutChapters").clone())
    };
    store
        .write(|tx| {
            assert_eq!(
                asks(tx)?,
                Value::Null,
                "nobody chose yet, so an app has nothing to send back"
            );
            settings::update(tx, "ann", &change(0, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(asks(tx)?, Value::Null, "saving something else chooses nothing");
            settings::update(tx, "ann", &change(1, &json!({"askAboutChapters": true})), &[], 50)?;
            assert_eq!(asks(tx)?, true);
            settings::update(tx, "ann", &change(2, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(asks(tx)?, true, "an app that doesn't know the choice leaves it alone");
            wordperch_intelligence::Intelligence::stop_asking_about_chapters(tx, "ann")?;
            assert_eq!(asks(tx)?, false);
            settings::update(tx, "ann", &change(4, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(asks(tx)?, false, "an app that doesn't know the choice leaves it alone");
            settings::update(tx, "ann", &change(5, &json!({"askAboutChapters": true})), &[], 50)?;
            assert_eq!(asks(tx)?, true);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn looking_for_books_waits_for_a_yes_and_an_older_app_does_not_change_the_answer() {
    let (_dir, store) = store();
    let agreed = |tx: &Connection| -> Result<Value, Error> {
        let state = settings::state::<Domains>(tx, "ann", false, None, &[], 50)?;
        Ok(at(&state, "/settings/lookForBooks").clone())
    };
    store
        .write(|tx| {
            assert_eq!(agreed(tx)?, Value::Null);
            settings::update(tx, "ann", &change(0, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(agreed(tx)?, Value::Null, "saving something else is no yes");
            settings::update(tx, "ann", &change(1, &json!({"lookForBooks": true})), &[], 50)?;
            settings::update(tx, "ann", &change(2, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(agreed(tx)?, true);
            settings::update(tx, "ann", &change(3, &json!({"lookForBooks": false})), &[], 50)?;
            settings::update(tx, "ann", &change(4, &json!({"keepNotes": true})), &[], 50)?;
            assert_eq!(agreed(tx)?, false);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn settings_offer_the_passages_the_servers_choice_and_qualified_accounts() {
    let (_dir, store) = store();
    let none: &[ModelOption] = &[];
    let models = [
        option("account:openrouter", "openrouter", "personal-credits", "ready"),
        option("account:claude", "anthropic", "claude-plan", "ready"),
        option("account:codex", "openai", "chatgpt-plan", "needs_sign_in"),
    ];
    store
        .write(|tx| {
            a_new_reader_sees_every_section(tx, &models)?;
            a_change_is_kept_and_shown(tx, none)?;
            unqualified_choices_are_refused(tx, &models);
            a_qualified_account_is_kept_once_chosen(tx, &models, none)?;
            acceptance_takes_the_servers_time(tx, &models, none)?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_connected_plan_can_be_the_default_and_answer_every_reading_task() {
    for (id, destination, plan) in [
        ("account:claude", "anthropic", "claude-plan"),
        ("account:codex", "openai", "chatgpt-plan"),
    ] {
        let (_dir, store) = store();
        let ready = [option(id, destination, plan, "ready")];
        let waiting = [option(id, destination, plan, "needs_sign_in")];
        let every = json!({"defaultModel": id, "tasks": {"ask": id, "explain": id, "quiz": id, "recap": id, "word": id, "xray": id}});
        store
            .write(|tx| {
                assert!(settings::update(tx, "ann", &change(0, &every), &waiting, 50).is_err());
                settings::update(tx, "ann", &change(0, &every), &ready, 50)?;
                let shown = settings::state::<Domains>(tx, "ann", false, None, &ready, 50)?;
                assert_eq!(at(&shown, "/settings/defaultModel"), id);
                assert_eq!(at(&shown, "/settings/tasks/quiz"), id);
                Ok::<_, Error>(())
            })
            .unwrap();
    }
}

#[test]
fn a_program_from_a_plugin_can_be_chosen_for_every_reading_task() {
    for payer in ["program-account", "program-shared"] {
        let (_dir, store) = store();
        let ready = [option("account:hello-agent", "Example", payer, "ready")];
        let waiting = [option("account:hello-agent", "Example", payer, "needs_sign_in")];
        let every = json!({"tasks": {"ask": "account:hello-agent", "explain": "account:hello-agent",
            "quiz": "account:hello-agent", "recap": "account:hello-agent", "word": "account:hello-agent",
            "xray": "account:hello-agent"}});
        store
            .write(|tx| {
                assert!(settings::update(tx, "ann", &change(0, &every), &waiting, 50).is_err());
                settings::update(tx, "ann", &change(0, &every), &ready, 50)
            })
            .unwrap();
    }
}
