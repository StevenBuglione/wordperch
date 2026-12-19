use std::future::Future;

use rusqlite::Connection;
use wordperch_accounts::Result;
use wordperch_domain::utf16;

use crate::automations::{HOOK, KINDS, Outcome, Record, Target};
use crate::targets::{self, Event};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub plugin: String,
    pub id: String,
    pub label: String,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Called {
    Delivered,
    Refused {
        message: String,
        retry: bool,
        retry_after: Option<i64>,
    },
    Unavailable,
    TimedOut,
    Failed,
}

pub trait Hooks: Sync {
    fn hooks(&self) -> Vec<Hook>;

    fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send;
}

impl<H: Hooks> Hooks for Option<H> {
    fn hooks(&self) -> Vec<Hook> {
        self.as_ref().map_or_else(Vec::new, Hooks::hooks)
    }

    fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send {
        let call = self.as_ref().map(|host| host.deliver(plugin, hook, event));
        async move {
            match call {
                Some(call) => call.await,
                None => Called::Unavailable,
            }
        }
    }
}

pub fn chosen(db: &Connection, principal: &str, plugin: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM plugin_registry_install WHERE plugin_id=?)
            OR EXISTS (SELECT 1 FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?)",
        [plugin, principal, plugin],
        |r| r.get::<_, i64>(0),
    )? == 1)
}

pub fn record_chosen(db: &Connection, record: &Record) -> Result<bool> {
    let plugin = record.config("plugin").unwrap_or_else(|| "null".into());
    chosen(db, &record.principal, plugin.split(':').next().unwrap_or_default())
}

pub fn targets(db: &Connection, principal: &str, running: &[Hook]) -> Result<Vec<Target>> {
    let mut out = Vec::new();
    for hook in running {
        if !chosen(db, principal, &hook.plugin)? {
            continue;
        }
        out.push(Target {
            target: HOOK.to_owned(),
            label: utf16::take(&hook.label, 60).into_owned(),
            events: KINDS
                .iter()
                .filter(|kind| hook.events.iter().any(|e| e == *kind))
                .map(|&kind| kind.to_owned())
                .collect(),
            available: true,
            reason: None,
            plugin: Some(hook.plugin.clone()),
            hook: Some(hook.id.clone()),
        });
    }
    Ok(out)
}

fn find(hooks: &impl Hooks, record: &Record) -> Option<Hook> {
    let (plugin, id) = (record.config("plugin")?, record.config("hook")?);
    hooks
        .hooks()
        .into_iter()
        .find(|hook| hook.plugin == plugin && hook.id == id)
}

pub async fn deliver(hooks: &impl Hooks, chosen: bool, record: &Record, event: &Event) -> Outcome {
    if !chosen {
        return Outcome::Failed("You turned this plugin off.".into());
    }
    let Some(hook) = find(hooks, record) else {
        return Outcome::Retry("The plugin isn't running.".into(), None);
    };
    if !hook.events.contains(&event.kind) {
        return Outcome::Skipped("The plugin no longer takes this event.".into());
    }
    match hooks.deliver(&hook.plugin, &hook.id, event).await {
        Called::Delivered => Outcome::Delivered(Some("Sent to the plugin.".into())),
        Called::Refused {
            message,
            retry,
            retry_after,
        } => {
            let said = format!("The plugin said: {}", utf16::take(&message, 200));
            if retry {
                Outcome::Retry(said, retry_after)
            } else {
                Outcome::Failed(said)
            }
        }
        Called::Unavailable => Outcome::Retry("The plugin isn't running.".into(), None),
        Called::TimedOut => Outcome::Retry("It took too long to answer.".into(), None),
        Called::Failed => Outcome::Retry("The plugin failed.".into(), None),
    }
}

pub async fn test(hooks: &impl Hooks, chosen: bool, record: &Record, now: i64) -> Result<Outcome> {
    if find(hooks, record).is_none() {
        return Ok(Outcome::Failed("The plugin isn't running.".into()));
    }
    let Some(kind) = record.events.first() else {
        return Ok(Outcome::Retry("It couldn't be sent.".into(), None));
    };
    let event = targets::sample(kind, now)?;
    Ok(deliver(hooks, chosen, record, &event).await)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use std::sync::Mutex;

    use serde_json::{Map, Value};

    use super::*;

    struct Stand {
        running: bool,
        next: Called,
        sent: Mutex<Vec<(String, String, String)>>,
    }

    impl Stand {
        fn new(next: Called) -> Self {
            Self {
                running: true,
                next,
                sent: Mutex::new(Vec::new()),
            }
        }
    }

    impl Hooks for Stand {
        fn hooks(&self) -> Vec<Hook> {
            if !self.running {
                return Vec::new();
            }
            vec![Hook {
                plugin: "lab".into(),
                id: "recorder".into(),
                label: format!("Record {}", "highlights ".repeat(8)),
                events: vec!["highlight.created".into(), "book.finished".into(), "other".into()],
            }]
        }

        fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send {
            self.sent
                .lock()
                .unwrap()
                .push((plugin.into(), hook.into(), event.kind.clone()));
            let next = self.next.clone();
            async move { next }
        }
    }

    fn record(events: &[&str], plugin: &str) -> Record {
        let mut config = Map::new();
        config.insert("plugin".into(), Value::String(plugin.into()));
        config.insert("hook".into(), Value::String("recorder".into()));
        Record {
            id: "a1".into(),
            principal: "5eef7c00-0000-4000-8000-00000000000a".into(),
            target: HOOK.into(),
            label: "Recorder".into(),
            events: events.iter().map(|&e| e.to_owned()).collect(),
            config,
            paused: false,
        }
    }

    fn event(kind: &str) -> Event {
        targets::sample(kind, 1_766_000_000).unwrap()
    }

    async fn outcome(next: Called, chosen: bool, kind: &str) -> Outcome {
        deliver(&Stand::new(next), chosen, &record(&[kind], "lab"), &event(kind)).await
    }

    #[tokio::test]
    async fn each_delivery_reads_as_the_reader_is_told() {
        let highlight = "highlight.created";
        assert_eq!(
            outcome(Called::Delivered, true, highlight).await,
            Outcome::Delivered(Some("Sent to the plugin.".into()))
        );
        assert_eq!(
            outcome(Called::Delivered, false, highlight).await,
            Outcome::Failed("You turned this plugin off.".into())
        );
        assert_eq!(
            outcome(Called::Delivered, true, "note.created").await,
            Outcome::Skipped("The plugin no longer takes this event.".into())
        );
        let busy = Called::Refused {
            message: "busy".into(),
            retry: true,
            retry_after: Some(30),
        };
        assert_eq!(
            outcome(busy, true, highlight).await,
            Outcome::Retry("The plugin said: busy".into(), Some(30))
        );
        let refused = Called::Refused {
            message: format!("{}😀", "x".repeat(199)),
            retry: false,
            retry_after: None,
        };
        assert_eq!(
            outcome(refused, true, highlight).await,
            Outcome::Failed(format!("The plugin said: {}?", "x".repeat(199)))
        );
        for (called, detail) in [
            (Called::Unavailable, "The plugin isn't running."),
            (Called::TimedOut, "It took too long to answer."),
            (Called::Failed, "The plugin failed."),
        ] {
            assert_eq!(
                outcome(called, true, highlight).await,
                Outcome::Retry(detail.into(), None)
            );
        }
        let mut stopped = Stand::new(Called::Delivered);
        stopped.running = false;
        assert_eq!(
            deliver(&stopped, true, &record(&[highlight], "lab"), &event(highlight)).await,
            Outcome::Retry("The plugin isn't running.".into(), None)
        );
        assert_eq!(
            deliver(&None::<Stand>, true, &record(&[highlight], "lab"), &event(highlight)).await,
            Outcome::Retry("The plugin isn't running.".into(), None)
        );
        assert_eq!(stopped.sent.lock().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn a_test_sends_a_sample_of_the_first_event_or_finds_no_plugin() {
        let stand = Stand::new(Called::Delivered);
        let tested = test(&stand, true, &record(&["book.finished", "highlight.created"], "lab"), 1).await;
        assert_eq!(tested.unwrap(), Outcome::Delivered(Some("Sent to the plugin.".into())));
        assert_eq!(
            *stand.sent.lock().unwrap(),
            [("lab".into(), "recorder".into(), "book.finished".into())]
        );
        let missing = test(&stand, true, &record(&["book.finished"], "gone"), 1).await;
        assert_eq!(missing.unwrap(), Outcome::Failed("The plugin isn't running.".into()));
        let off = test(&stand, false, &record(&["book.finished"], "lab"), 1).await;
        assert_eq!(off.unwrap(), Outcome::Failed("You turned this plugin off.".into()));
        let none = test(&stand, true, &record(&[], "lab"), 1).await;
        assert_eq!(none.unwrap(), Outcome::Retry("It couldn't be sent.".into(), None));
    }

    #[test]
    fn hooks_are_offered_to_readers_who_may_use_their_plugin() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE plugin_registry_install(plugin_id TEXT PRIMARY KEY);
             CREATE TABLE plugin_reader_choice(principal_id TEXT, plugin_id TEXT, PRIMARY KEY(principal_id, plugin_id));",
        )
        .unwrap();
        let ann = "5eef7c00-0000-4000-8000-00000000000a";
        let running = Stand::new(Called::Delivered).hooks();
        let offered = targets(&db, ann, &running).unwrap();
        assert_eq!(offered.len(), 1);
        let target = &offered[0];
        assert_eq!(target.label, format!("Record {}", "highlights ".repeat(8))[..60]);
        assert_eq!(target.events, ["book.finished", "highlight.created"]);
        assert_eq!(
            (target.plugin.as_deref(), target.hook.as_deref()),
            (Some("lab"), Some("recorder"))
        );
        assert!(target.available && target.reason.is_none());
        db.execute("INSERT INTO plugin_registry_install VALUES('lab')", [])
            .unwrap();
        assert_eq!(targets(&db, ann, &running).unwrap(), Vec::<Target>::new());
        assert!(!record_chosen(&db, &record(&[], "lab")).unwrap());
        db.execute("INSERT INTO plugin_reader_choice VALUES(?, 'lab')", [ann])
            .unwrap();
        assert_eq!(targets(&db, ann, &running).unwrap(), offered);
        assert!(record_chosen(&db, &record(&[], "lab")).unwrap());
    }
}
