//! Readers' automations delivering to the host lab's hook through the host (slice 7c), as Kotlin's
//! `AutomationsTest.aPluginHookIsAnAutomationLikeAnyOther` and `PluginRegistryTest`'s hook case do: a hook is offered
//! once its plugin runs and the reader may use it, an automation is made and changed against what the hook takes, and
//! the round's deliveries, retries, refusals and tests read as Kotlin's `HookTarget` says them, in Kotlin's rows.
#![allow(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use common::{LAB, LAB_PERMISSIONS, Lab, fixture};
use rusqlite::Connection;
use wordperch_notify::automations::{self, Change, Input, Options, Outcome, Record, Target};
use wordperch_notify::hooks::{self, Hooks as _};
use wordperch_notify::targets::{Book, Event, Highlight};
use wordperch_store::DATABASE_FILE;

/// Readers for these tests (the `5eef7c00-` seed prefix).
const ANN: &str = "5eef7c00-0000-4000-8000-00000000000a";
const BOB: &str = "5eef7c00-0000-4000-8000-00000000000b";
const NOW: i64 = 1_766_000_000;

fn db(lab: &Lab) -> Connection {
    let db = Connection::open(lab.dir.path().join(DATABASE_FILE)).unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db
}

fn readers(db: &Connection) {
    db.execute_batch(&format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('5eef7c00-c', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
             VALUES('{ANN}', '5eef7c00-c', '1', 'Ann', x'01', 1), ('{BOB}', '5eef7c00-c', '2', 'Bob', x'01', 1);"
    ))
    .unwrap();
}

fn options() -> Options {
    Options {
        export_root: None,
        allow_private: false,
        readwise: "https://readwise.test/".into(),
    }
}

fn input(events: &[&str]) -> Input {
    Input {
        target: automations::HOOK.into(),
        label: "Recorder".into(),
        events: events.iter().map(|&e| e.to_owned()).collect(),
        url: None,
        folder: None,
        token: None,
        plugin: Some(LAB.into()),
        hook: Some("recorder".into()),
    }
}

fn offered(lab: &Lab, db: &Connection, reader: &str) -> Vec<Target> {
    hooks::targets(db, reader, &lab.host.hooks()).unwrap()
}

/// An event waiting for `automation`, as `Automations.emit` writes it.
fn emit(db: &Connection, automation: &str, id: &str) {
    db.execute(
        "INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at) VALUES(?, ?, 'highlight.created', ?, 'b1', '{}', ?)",
        rusqlite::params![id, ANN, id, NOW],
    )
    .unwrap();
    db.execute(
        "INSERT INTO automation_delivery(automation_id, event_id, state, next_at) VALUES(?, ?, 'pending', ?)",
        rusqlite::params![automation, id, NOW],
    )
    .unwrap();
}

fn highlight(id: &str, quote: &str) -> Event {
    Event {
        id: id.into(),
        kind: "highlight.created".into(),
        at: NOW,
        book: Book {
            id: "b1".into(),
            title: "A Synthetic Book".into(),
            authors: vec!["Ada Example".into()],
        },
        chapter: None,
        highlight: Some(Highlight {
            id: "h1".into(),
            quote: quote.into(),
            note: String::new(),
            href: "c1.xhtml".into(),
            chapter: Some(1),
        }),
        quiz: None,
        text_withheld: false,
    }
}

/// One pass of the front door's round over hooks: each due delivery, its event built with `quote`, sent and recorded.
async fn round(lab: &Lab, db: &Connection, now: i64, quote: &str) -> usize {
    let due = automations::due(db, now, 20, true).unwrap();
    for item in &due {
        let record = automations::record(db, &item.automation).unwrap().unwrap();
        let chosen = hooks::record_chosen(db, &record).unwrap();
        let outcome = hooks::deliver(&lab.host, chosen, &record, &highlight(&item.event, quote)).await;
        automations::finish(db, item, &outcome, now, 0.0).unwrap();
    }
    due.len()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_hook_is_an_automation_like_any_other() {
    let lab = Lab::new(|_| {});
    let db = db(&lab);
    readers(&db);
    lab.host.install(fixture("host-lab")).await.unwrap();
    assert_eq!(offered(&lab, &db, ANN), [], "an unapproved plugin offers nothing");
    let permissions: Vec<String> = LAB_PERMISSIONS.iter().map(|&p| p.to_owned()).collect();
    lab.host.approve(LAB, &permissions).await.unwrap();
    let targets = offered(&lab, &db, ANN);
    assert_eq!(targets.len(), 1);
    assert_eq!(
        serde_json::to_value(&targets[0]).unwrap(),
        serde_json::json!({"target": "hook", "label": "Record highlights", "events": ["highlight.created"],
                           "available": true, "reason": null, "plugin": LAB, "hook": "recorder"})
    );

    let refused = automations::create(&db, ANN, &input(&["book.added"]), &options(), &targets, NOW);
    assert_eq!(format!("{:?}", refused.unwrap_err()), "Failure(\"invalid_automation\")");
    let unoffered = automations::create(&db, ANN, &input(&["highlight.created"]), &options(), &[], NOW);
    assert_eq!(
        format!("{:?}", unoffered.unwrap_err()),
        "Failure(\"invalid_automation\")"
    );
    let record = automations::create(&db, ANN, &input(&["highlight.created"]), &options(), &targets, NOW).unwrap();
    let config: String = db
        .query_row("SELECT config FROM automation WHERE id=?", [&record.id], |r| r.get(0))
        .unwrap();
    assert_eq!(config, format!(r#"{{"plugin":"{LAB}","hook":"recorder"}}"#));

    // A highlight the plugin is busy with is tried again when it says, and waits; the next round sends it.
    emit(&db, &record.id, "5eef7c00-e1");
    assert_eq!(
        automations::due(&db, NOW, 20, false).unwrap().len(),
        0,
        "Kotlin's round sends hooks"
    );
    assert_eq!(round(&lab, &db, NOW, "busy").await, 1);
    let view = automations::view(&db, ANN, &record.id).unwrap();
    let last = view.last.unwrap();
    assert_eq!(
        (last.state.as_str(), last.detail.as_deref()),
        ("retrying", Some("The plugin said: busy"))
    );
    let waiting = &automations::deliveries(&db, ANN, &record.id).unwrap()[0];
    assert!(waiting.next_at.unwrap() >= NOW + 30);
    assert_eq!(round(&lab, &db, NOW + 10, "A line").await, 0);
    assert_eq!(round(&lab, &db, NOW + 3600, "A line").await, 1);
    let last = automations::view(&db, ANN, &record.id).unwrap().last.unwrap();
    assert_eq!(
        (last.state.as_str(), last.detail.as_deref()),
        ("delivered", Some("Sent to the plugin."))
    );
    assert_eq!(
        lab.row(LAB, "event/5eef7c00-e1").as_deref(),
        Some("recorder highlight.created")
    );

    // A test sends a sample of the automation's first event.
    let tested = hooks::test(&lab.host, true, &record, NOW).await.unwrap();
    assert_eq!(tested, Outcome::Delivered(Some("Sent to the plugin.".into())));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hooks_follow_the_readers_choice_and_the_running_plugin() {
    let lab = Lab::new(|_| {});
    let db = db(&lab);
    readers(&db);
    lab.running_lab().await;
    let targets = offered(&lab, &db, ANN);
    let record = automations::create(&db, ANN, &input(&["highlight.created"]), &options(), &targets, NOW).unwrap();
    let deliver = async |record: &Record| {
        let chosen = hooks::record_chosen(&db, record).unwrap();
        hooks::deliver(&lab.host, chosen, record, &highlight("5eef7c00-e2", "A line")).await
    };

    // Events the hook no longer takes are skipped; a change is checked against what it takes now.
    let mut other = record.clone();
    other.events = vec!["book.finished".into()];
    let mut finished = highlight("5eef7c00-e3", "");
    finished.kind = "book.finished".into();
    assert_eq!(
        hooks::deliver(&lab.host, true, &other, &finished).await,
        Outcome::Skipped("The plugin no longer takes this event.".into())
    );
    let change = |events: &[&str]| Change {
        paused: None,
        label: None,
        events: Some(events.iter().map(|&e| e.to_owned()).collect()),
    };
    let refused = automations::change(&db, &record, &change(&["book.finished"]), &targets, NOW);
    assert_eq!(format!("{:?}", refused.unwrap_err()), "Failure(\"invalid_automation\")");

    // From a registry, the hook serves only readers who turned its plugin on.
    db.execute(
        "INSERT INTO plugin_registry_install VALUES(?, 'r1', 'https://registry.test/', '1.0.0', ?, 'k1', 'Tests', '[]', ?)",
        rusqlite::params![LAB, "0".repeat(64), NOW],
    )
    .unwrap();
    assert_eq!(offered(&lab, &db, ANN), []);
    assert_eq!(
        deliver(&record).await,
        Outcome::Failed("You turned this plugin off.".into())
    );
    db.execute(
        "INSERT INTO plugin_reader_choice VALUES(?, ?, ?)",
        rusqlite::params![ANN, LAB, NOW],
    )
    .unwrap();
    assert_eq!(offered(&lab, &db, ANN), targets);
    assert_eq!(offered(&lab, &db, BOB), []);
    assert_eq!(
        deliver(&record).await,
        Outcome::Delivered(Some("Sent to the plugin.".into()))
    );

    // A plugin that isn't running is tried again; its test says so; a change keeps to the events already chosen.
    lab.host.set_enabled(LAB, false).await.unwrap();
    assert_eq!(offered(&lab, &db, ANN), []);
    assert_eq!(
        deliver(&record).await,
        Outcome::Retry("The plugin isn't running.".into(), None)
    );
    assert_eq!(
        hooks::test(&lab.host, true, &record, NOW).await.unwrap(),
        Outcome::Failed("The plugin isn't running.".into())
    );
    automations::change(&db, &record, &change(&["highlight.created"]), &[], NOW).unwrap();
    let kept = automations::change(&db, &record, &change(&["book.finished"]), &[], NOW);
    assert_eq!(format!("{:?}", kept.unwrap_err()), "Failure(\"invalid_automation\")");
}
