use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_crypto::Keyset;

use super::{NOW, OTHER, READER, held, input, options, refused, some, strings};
use crate::automations::{Automations, Change, HOOK, Input, MARKDOWN, READWISE, Record, WEBHOOK};
use crate::vapid::Vapid;

fn webhook(url: &str) -> Input {
    Input {
        url: Some(url.to_owned()),
        ..input(WEBHOOK, "Hooks", &["book.finished"])
    }
}

fn markdown(folder: &str) -> Input {
    Input {
        folder: Some(folder.to_owned()),
        ..input(MARKDOWN, "Notes", &["note.created"])
    }
}

fn readwise(token: &str, events: &[&str]) -> Input {
    Input {
        token: Some(token.to_owned()),
        ..input(READWISE, "Readwise", events)
    }
}

const fn change(paused: Option<bool>, label: Option<String>, events: Option<Vec<String>>) -> Change {
    Change { paused, label, events }
}

pub fn an_automation_is_created_changed_listed_and_deleted<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let on = options(true, false);
    let club = Input {
        label: "  Book club  ".to_owned(),
        events: strings(&["note.created", "book.finished", "note.created"]),
        ..webhook(" https://hooks.example.test/club ")
    };
    let hook = held("create a webhook", N::create(db, READER, &club, &on, &[], NOW))?;
    assert_eq!((hook.label.as_str(), hook.target.as_str()), ("Book club", WEBHOOK));
    assert_eq!(hook.events, ["book.finished", "note.created"]);
    assert_eq!(hook.config("url").as_deref(), Some("https://hooks.example.test/club"));
    assert!(!hook.paused);
    let notes = held(
        "create a folder",
        N::create(db, READER, &markdown(" Reading notes "), &on, &[], NOW + 1),
    )?;
    assert_eq!(notes.config("folder").as_deref(), Some("Reading notes"));
    let wise = held(
        "create a Readwise link",
        N::create(
            db,
            READER,
            &readwise("token", &["highlight.created"]),
            &on,
            &[],
            NOW + 2,
        ),
    )?;
    let views = held("list", N::list(db, READER))?;
    let ids: Vec<&str> = views.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids, [hook.id.as_str(), notes.id.as_str(), wise.id.as_str()]);
    let first = some("the webhook view", views.first())?;
    assert_eq!((first.created_at, first.waiting), (NOW, 0));
    assert_eq!(first.url.as_deref(), Some("https://hooks.example.test/club"));
    assert!(first.last.is_none() && first.folder.is_none());
    held(
        "pause and rename",
        N::change(
            db,
            &hook,
            &change(Some(true), Some(" Club ".to_owned()), None),
            &[],
            NOW + 3,
        ),
    )?;
    let paused = held("paused view", N::view(db, READER, &hook.id))?;
    assert!(paused.paused);
    assert_eq!(
        (paused.label.as_str(), paused.events.clone()),
        ("Club", hook.events.clone())
    );
    let kept = held("own", N::own(db, READER, &hook.id))?;
    held(
        "choose other events",
        N::change(
            db,
            &kept,
            &change(None, None, Some(strings(&["quiz.completed"]))),
            &[],
            NOW + 4,
        ),
    )?;
    let changed = held("changed record", N::own(db, READER, &hook.id))?;
    assert_eq!(
        (changed.events, changed.label.as_str(), changed.paused),
        (strings(&["quiz.completed"]), "Club", true)
    );
    only_its_reader_sees_and_deletes_it::<D, N>(db, &hook.id, &notes.id)?;
    Ok(())
}

fn only_its_reader_sees_and_deletes_it<D, N>(db: &D::Conn, id: &str, kept: &str) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    assert!(held("another reader's list", N::list(db, OTHER))?.is_empty());
    refused("another reader's own", N::own(db, OTHER, id), "automation_not_found")?;
    refused("another reader's view", N::view(db, OTHER, id), "automation_not_found")?;
    refused(
        "another reader's delete",
        N::delete(db, OTHER, id),
        "automation_not_found",
    )?;
    held("delete", N::delete(db, READER, id))?;
    assert_eq!(held("list after delete", N::list(db, READER))?.len(), 2);
    refused("deleted view", N::view(db, READER, id), "automation_not_found")?;
    assert!(held("deleted record", N::record(db, id))?.is_none());
    assert_eq!(
        some("kept record", held("record", N::record(db, kept))?)?.principal,
        READER
    );
    Ok(())
}

fn invalid_inputs() -> Vec<(&'static str, Input)> {
    let hooks = webhook("https://h.example.test/");
    vec![
        (
            "a blank label",
            Input {
                label: " ".to_owned(),
                ..hooks.clone()
            },
        ),
        (
            "a long label",
            Input {
                label: "x".repeat(61),
                ..hooks.clone()
            },
        ),
        (
            "no events",
            Input {
                events: Vec::new(),
                ..hooks.clone()
            },
        ),
        (
            "an unknown event",
            Input {
                events: strings(&["book.burned"]),
                ..hooks.clone()
            },
        ),
        ("a Readwise book event", readwise("token", &["book.finished"])),
        (
            "a webhook without its address",
            Input {
                url: None,
                ..hooks.clone()
            },
        ),
        ("a plain http webhook", webhook("http://h.example.test/")),
        ("a webhook with a fragment", webhook("https://h.example.test/#x")),
        ("a hidden folder", markdown(".hidden")),
        ("a nested folder", markdown("a/b")),
        ("a Readwise link without a token", readwise(" ", &["note.created"])),
        ("an unknown target", input("smoke", "Smoke", &["book.finished"])),
        (
            "a hook nobody offers",
            Input {
                plugin: Some("lab".to_owned()),
                hook: Some("recorder".to_owned()),
                ..input(HOOK, "Lab", &["book.finished"])
            },
        ),
        (
            "a plugin on a built-in target",
            Input {
                plugin: Some("lab".to_owned()),
                ..hooks
            },
        ),
    ]
}

pub fn an_automation_is_refused_until_it_is_valid<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D>,
{
    let on = options(true, false);
    let create = |input: &Input| N::create(db, READER, input, &on, &[], NOW);
    let invalid = "invalid_automation";
    for (step, refused_input) in invalid_inputs() {
        refused(step, create(&refused_input), invalid)?;
    }
    refused(
        "a folder with no export root",
        N::create(db, READER, &markdown("Notes"), &options(false, false), &[], NOW),
        "automation_target_unavailable",
    )?;
    let private = held(
        "a plain http webhook where private addresses are allowed",
        N::create(
            db,
            OTHER,
            &webhook("http://10.0.0.2/hook"),
            &options(false, true),
            &[],
            NOW,
        ),
    )?;
    refused(
        "a blank label change",
        N::change(db, &private, &change(None, Some(" ".to_owned()), None), &[], NOW),
        invalid,
    )?;
    refused(
        "an unknown event change",
        N::change(
            db,
            &private,
            &change(None, None, Some(strings(&["book.burned"]))),
            &[],
            NOW,
        ),
        invalid,
    )?;
    assert_eq!(held("a trimmed token", N::readwise_token(Some(" abc ")))?, "abc");
    refused("a control in a token", N::readwise_token(Some("a\u{7}b")), invalid)?;
    refused("a long token", N::readwise_token(Some(&"t".repeat(401))), invalid)?;
    for n in 0..20 {
        held(
            "fill the automations",
            create(&Input {
                label: format!("Hook {n}"),
                ..webhook("https://h.example.test/")
            }),
        )?;
    }
    refused(
        "a twenty-first automation",
        create(&webhook("https://h.example.test/")),
        "automation_limit",
    )?;
    Ok(())
}

pub fn secrets_are_sealed_for_their_automation_and_the_push_key_is_kept<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    N: Automations<D> + Vapid<D>,
{
    let aead = held("key", held("keyset", Keyset::generate())?.aead())?;
    let on = options(true, false);
    let hook = held(
        "create",
        N::create(db, READER, &webhook("https://h.example.test/"), &on, &[], NOW),
    )?;
    let wise = held(
        "create Readwise",
        N::create(db, READER, &readwise("token", &["note.created"]), &on, &[], NOW),
    )?;
    assert!(held("no secret yet", N::secret(db, &aead, &hook))?.is_none());
    held("seal", N::seal(db, &aead, &hook, "signing-secret"))?;
    assert_eq!(
        held("open", N::secret(db, &aead, &hook))?.as_deref(),
        Some("signing-secret")
    );
    assert!(held("another automation", N::secret(db, &aead, &wise))?.is_none());
    held("seal Readwise", N::seal(db, &aead, &wise, "readwise-token"))?;
    assert_eq!(
        held("open Readwise", N::secret(db, &aead, &wise))?.as_deref(),
        Some("readwise-token")
    );
    let moved = Record {
        principal: OTHER.to_owned(),
        ..hook.clone()
    };
    assert!(held("opened for another reader", N::secret(db, &aead, &moved))?.is_none());
    let other = held("other key", held("other keyset", Keyset::generate())?.aead())?;
    assert!(held("another key", N::secret(db, &other, &hook))?.is_none());
    let key = held("push key", <N as Vapid<D>>::get_or_create(db, &aead))?;
    let again = held("push key again", <N as Vapid<D>>::get_or_create(db, &aead))?;
    assert_eq!(key.public(), again.public());
    Ok(())
}
