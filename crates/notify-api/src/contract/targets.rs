use std::fmt::Debug;
use std::future::{Future, ready as now_ready};
use std::path::{Path, PathBuf};

use wordperch_core::db::Db;
use wordperch_core::language::Language;
use wordperch_crypto::tokens::automation_folder;
use wordperch_crypto::webpush::VapidKey;

use super::{NOW, OTHER, READER, held, input, options, ready, record, refused, some, strings};
use crate::automations::{self, Automations, HOOK, Input, MARKDOWN, Outcome, READWISE, Target, WEBHOOK};
use crate::hooks::{Called, Hook, Hooks, HooksCalls};
use crate::push::{Device, Message};
use crate::sender::{self, Sender};
use crate::targets::{Event, Note, Targets};

const REGISTRY_PLUGIN: &str = "registry-lab";
const LOCAL_PLUGIN: &str = "local-lab";
const RELAY_REFUSED: &str = "WORDPERCH_PUSH_RELAY must be https.";

#[derive(Debug)]
struct Stand {
    answer: Called,
}

impl Hooks for Stand {
    fn hooks(&self) -> Vec<Hook> {
        vec![
            Hook {
                plugin: REGISTRY_PLUGIN.to_owned(),
                id: "recorder".to_owned(),
                label: format!("Record {}", "highlights ".repeat(8)),
                events: strings(&["highlight.created", "book.finished", "other"]),
            },
            Hook {
                plugin: LOCAL_PLUGIN.to_owned(),
                id: "shelf".to_owned(),
                label: "Shelf".to_owned(),
                events: strings(&["book.added"]),
            },
        ]
    }

    fn deliver(&self, _plugin: &str, _hook: &str, _event: &Event) -> impl Future<Output = Called> + Send {
        now_ready(self.answer.clone())
    }
}

fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
}

fn push(pairs: &'static [(&'static str, &'static str)], origin: &str) -> Result<sender::Options, &'static str> {
    sender::Options::read(&env(pairs), origin)
}

fn names(targets: &[Target]) -> Vec<&str> {
    targets.iter().map(|t| t.target.as_str()).collect()
}

pub fn built_in_targets_follow_the_servers_options<D, N>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    N: Automations<D>,
{
    let unset = automations::Options::read(&env(&[]));
    assert_eq!((unset.export_root.clone(), unset.allow_private), (None, false));
    assert_eq!(unset.readwise, "https://readwise.io/");
    let set = automations::Options::read(&env(&[
        ("WORDPERCH_AUTOMATION_EXPORT_DIR", " /srv/wordperch/../exports/./notes "),
        ("WORDPERCH_AUTOMATION_ALLOW_PRIVATE", "true"),
        ("WORDPERCH_AUTOMATION_READWISE_URL", " https://readwise.invalid/ "),
    ]));
    assert_eq!(set.export_root, Some(PathBuf::from("/srv/exports/notes")));
    assert!(set.allow_private);
    assert_eq!(set.readwise, "https://readwise.invalid/");
    let blank = automations::Options::read(&env(&[
        ("WORDPERCH_AUTOMATION_EXPORT_DIR", "  "),
        ("WORDPERCH_AUTOMATION_ALLOW_PRIVATE", "yes"),
    ]));
    assert_eq!((blank.export_root, blank.allow_private), (None, false));
    let closed = N::built_in_targets(&unset, false);
    assert_eq!(names(&closed), [MARKDOWN, WEBHOOK, READWISE]);
    assert!(closed.iter().all(|t| !t.available && t.reason.is_some()));
    assert!(closed.iter().all(|t| t.plugin.is_none() && t.hook.is_none()));
    let readwise = some("Readwise", closed.iter().find(|t| t.target == READWISE))?;
    assert_eq!(readwise.events, ["highlight.created", "note.created"]);
    let webhook = some("webhook", closed.iter().find(|t| t.target == WEBHOOK))?;
    assert_eq!(webhook.events.len(), 6);
    let vault_only = N::built_in_targets(&unset, true);
    let open: Vec<&str> = vault_only
        .iter()
        .filter(|t| t.available)
        .map(|t| t.target.as_str())
        .collect();
    assert_eq!(open, [WEBHOOK, READWISE]);
    let all = N::built_in_targets(&set, true);
    assert!(all.iter().all(|t| t.available && t.reason.is_none()));
    Ok(())
}

pub fn the_push_sender_needs_an_https_relay_and_its_secret<D, N>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    N: Sender<D>,
{
    let plain = held("no relay", push(&[], "https://reader.example.test"))?;
    assert_eq!(
        (
            plain.relay.as_deref(),
            plain.relay_secret.as_deref(),
            plain.allow_private
        ),
        (None, None, false)
    );
    assert_eq!(plain.subject, "https://reader.example.test");
    let local = held("http origin", push(&[], "http://reader.example.test"))?;
    assert_eq!(local.subject, "mailto:wordperch@localhost");
    let contact = held(
        "contact",
        push(
            &[("WORDPERCH_PUSH_CONTACT", "mailto:owner@example.test")],
            "https://reader.example.test",
        ),
    )?;
    assert_eq!(contact.subject, "mailto:owner@example.test");
    assert_eq!(
        push(
            &[
                ("WORDPERCH_PUSH_RELAY", "http://relay.example.test"),
                ("WORDPERCH_PUSH_RELAY_SECRET", "s")
            ],
            ""
        )
        .err(),
        Some(RELAY_REFUSED)
    );
    assert_eq!(
        push(
            &[
                ("WORDPERCH_PUSH_RELAY", "not a url"),
                ("WORDPERCH_PUSH_RELAY_SECRET", "s")
            ],
            ""
        )
        .err(),
        Some(RELAY_REFUSED)
    );
    refused(
        "a relay without its secret",
        push(&[("WORDPERCH_PUSH_RELAY", "https://relay.example.test")], ""),
        "WORDPERCH_PUSH_RELAY_SECRET",
    )?;
    let relay = held(
        "an https relay",
        push(
            &[
                ("WORDPERCH_PUSH_RELAY", " https://relay.example.test/ "),
                ("WORDPERCH_PUSH_RELAY_SECRET", "relay-secret"),
                ("WORDPERCH_PUSH_ALLOW_PRIVATE", "true"),
            ],
            "",
        ),
    )?;
    assert_eq!(relay.relay.as_deref(), Some("https://relay.example.test/"));
    assert_eq!(
        (relay.relay_secret.as_deref(), relay.allow_private),
        (Some("relay-secret"), true)
    );
    let loopback = held(
        "a loopback relay",
        push(
            &[
                ("WORDPERCH_PUSH_RELAY", "http://127.0.0.1:8090"),
                ("WORDPERCH_PUSH_RELAY_SECRET", "s"),
            ],
            "",
        ),
    )?;
    assert_eq!(loopback.relay.as_deref(), Some("http://127.0.0.1:8090/"));
    a_relay_message_without_a_relay_is_gone::<D, N>(&plain)?;
    Ok(())
}

fn a_relay_message_without_a_relay_is_gone<D, N>(plain: &sender::Options) -> Result<(), String>
where
    D: Db,
    N: Sender<D>,
{
    let device = Device {
        principal: READER.to_owned(),
        id: "device-phone".to_owned(),
        name: "Phone".to_owned(),
        transport: "relay".to_owned(),
        endpoint: "a1".repeat(32),
        p256dh: None,
        auth: None,
        form: "phone".to_owned(),
        utc_offset_minutes: 0,
        pushed_through: NOW,
        failures: 0,
        language: Language::English,
    };
    let message = Message {
        id: "news".to_owned(),
        kind: "book".to_owned(),
        title: "New book".to_owned(),
        body: String::new(),
        book: None,
        at: NOW,
    };
    let (vapid, _) = held("push key", VapidKey::generate())?;
    let (outcome, detail) = ready("send without a relay", N::send(plain, &device, &message, &vapid, NOW))?;
    assert_eq!(
        (outcome, detail.as_deref()),
        (sender::Outcome::Gone, Some("relay is off"))
    );
    Ok(())
}

pub fn plugin_hooks_are_offered_to_readers_who_chose_them<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D> + HooksCalls<D> + Targets<D>,
{
    let delivered = Stand {
        answer: Called::Delivered,
    };
    let running = delivered.hooks();
    let offered = held("offered", N::targets(db, READER, &running))?;
    assert_eq!(names(&offered), [HOOK, HOOK]);
    let recorder = some(
        "recorder",
        offered.iter().find(|t| t.plugin.as_deref() == Some(REGISTRY_PLUGIN)),
    )?;
    assert_eq!(recorder.events, ["book.finished", "highlight.created"]);
    assert_eq!((recorder.hook.as_deref(), recorder.available), (Some("recorder"), true));
    assert_eq!(recorder.label.chars().count(), 60);
    let others = held("offered to another reader", N::targets(db, OTHER, &running))?;
    let plugins: Vec<Option<&str>> = others.iter().map(|t| t.plugin.as_deref()).collect();
    assert_eq!(plugins, [Some(LOCAL_PLUGIN)]);
    let chosen = Input {
        plugin: Some(REGISTRY_PLUGIN.to_owned()),
        hook: Some("recorder".to_owned()),
        ..input(HOOK, "Recorder", &["highlight.created"])
    };
    let on = options(false, false);
    refused(
        "a hook the reader did not choose",
        N::create(db, OTHER, &chosen, &on, &others, NOW),
        "invalid_automation",
    )?;
    let hook = held("create", N::create(db, READER, &chosen, &on, &offered, NOW))?;
    assert_eq!(hook.config("plugin").as_deref(), Some(REGISTRY_PLUGIN));
    assert_eq!(hook.config("hook").as_deref(), Some("recorder"));
    assert_eq!(hook.events, ["highlight.created"]);
    assert!(held("chosen", N::record_chosen(db, &hook))?);
    let theirs = automations::Record {
        principal: OTHER.to_owned(),
        ..hook.clone()
    };
    assert!(!held("not chosen", N::record_chosen(db, &theirs))?);
    a_chosen_hook_answers_as_its_plugin_does::<D, N>(&delivered, &hook)?;
    Ok(())
}

fn a_chosen_hook_answers_as_its_plugin_does<D, N>(delivered: &Stand, hook: &automations::Record) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: HooksCalls<D> + Targets<D>,
{
    let highlight = held("sample", N::sample("highlight.created", NOW, Language::English))?;
    let added = held("sample book", N::sample("book.added", NOW, Language::English))?;
    let deliver = |stand: &Stand, chosen: bool, event: &Event| ready("deliver", N::deliver(stand, chosen, hook, event));
    assert_eq!(
        deliver(delivered, true, &highlight)?,
        Outcome::Delivered(Some("Sent to the plugin.".to_owned()))
    );
    assert!(matches!(deliver(delivered, false, &highlight)?, Outcome::Failed(_)));
    assert!(matches!(deliver(delivered, true, &added)?, Outcome::Skipped(_)));
    let busy = Stand {
        answer: Called::Refused {
            message: "busy".to_owned(),
            retry: true,
            retry_after: Some(60),
        },
    };
    assert_eq!(
        deliver(&busy, true, &highlight)?,
        Outcome::Retry("The plugin said: busy".to_owned(), Some(60))
    );
    let stopped: Option<Stand> = None;
    assert!(matches!(
        ready("deliver to nothing", N::deliver(&stopped, true, hook, &highlight))?,
        Outcome::Retry(_, None)
    ));
    let tested = held(
        "test",
        ready("test", N::test(delivered, true, hook, NOW, Language::English))?,
    )?;
    assert_eq!(tested.state(), "delivered");
    let missing = held(
        "test nothing",
        ready("test nothing", N::test(&stopped, true, hook, NOW, Language::English))?,
    )?;
    assert_eq!(missing.state(), "failed");
    Ok(())
}

pub fn markdown_exports_take_the_notes_their_automation_chose<D, N>(_db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Targets<D>,
{
    let event = held("sample", N::sample("book.finished", NOW, Language::English))?;
    assert_eq!(
        (event.kind.as_str(), event.at, event.text_withheld),
        ("book.finished", NOW, false)
    );
    assert!(event.id.starts_with("test-"));
    assert!(event.chapter.is_none() && event.highlight.is_none() && event.quiz.is_none());
    assert_eq!(N::cap("short", 10), "short");
    let capped = N::cap(&"word ".repeat(10), 10);
    assert_eq!(capped, "word word…");
    let root = Path::new("/srv/wordperch/exports");
    let notes = record(READER, MARKDOWN, &["note.created"], &[("folder", "Reading notes")]);
    let folder = some("folder", N::markdown_folder(Some(root), &notes))?;
    assert_eq!(folder, root.join(automation_folder(READER)).join("Reading notes"));
    assert!(N::markdown_folder(None, &notes).is_none());
    let unnamed = record(READER, MARKDOWN, &["note.created"], &[]);
    assert!(N::markdown_folder(Some(root), &unnamed).is_none());
    assert!(N::lists_notes(&notes));
    assert!(!N::lists_notes(&record(READER, MARKDOWN, &["book.finished"], &[])));
    let written = || {
        vec![
            Note {
                quote: "The lantern burned low.".to_owned(),
                body: " ".to_owned(),
                chapter: Some("The Oiled Gate".to_owned()),
            },
            Note {
                quote: "The harbour was quiet.".to_owned(),
                body: "Quiet like the first chapter.".to_owned(),
                chapter: None,
            },
        ]
    };
    let kept = N::chosen_notes(&notes, written());
    let bodies: Vec<&str> = kept.iter().map(|n| n.body.as_str()).collect();
    assert_eq!(bodies, ["Quiet like the first chapter."]);
    let highlights = record(READER, MARKDOWN, &["highlight.created"], &[]);
    let quotes: Vec<String> = N::chosen_notes(&highlights, written())
        .into_iter()
        .map(|n| n.quote)
        .collect();
    assert_eq!(quotes, ["The lantern burned low."]);
    assert_eq!(
        N::chosen_notes(
            &record(READER, MARKDOWN, &["note.created", "highlight.created"], &[]),
            written()
        )
        .len(),
        2
    );
    assert_eq!(
        N::markdown_test(None),
        Outcome::Failed("The owner hasn't set a folder for exports on this server.".to_owned())
    );
    Ok(())
}
