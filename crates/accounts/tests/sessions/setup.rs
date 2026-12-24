use super::*;

fn library(store: &Store) {
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
                 INSERT INTO library_active_source VALUES(1, 'c1');",
            )?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

#[test]
fn printing_a_first_start_never_shows_the_code() {
    use wordperch_accounts::owner::FirstStart;
    let start = FirstStart::Issued("made-up-code".to_owned());
    for printed in [format!("{start:?}"), format!("{start:#?}")] {
        assert_eq!(printed, "Issued");
    }
}

#[test]
fn a_first_start_offers_one_code_and_keeps_one_the_owner_already_made() {
    use wordperch_accounts::owner::{CODE_ATTEMPTS, CODE_SECONDS, FirstStart};
    let (_dir, store) = store();
    let now = 1_000_000;
    let start = |at| store.write(|tx| owner::first_start(tx, at)).unwrap();
    let claim = |code: &str, at| {
        store
            .write(|tx| owner::claim(tx, code, "Owner", owner::Stay::Brief, at))
            .unwrap()
    };
    let made = store.write(|tx| owner::issue(tx, false, now)).unwrap();
    assert_eq!(start(now + 1), FirstStart::CodeWaiting);
    assert_eq!(start(now + CODE_SECONDS - 1), FirstStart::CodeWaiting);
    let FirstStart::Issued(first) = start(now + CODE_SECONDS) else {
        panic!("an expired code is replaced")
    };
    let now = now + CODE_SECONDS;
    assert_eq!(claim(&made, now), Claim::Invalid);
    assert_eq!(start(now + 1), FirstStart::CodeWaiting, "a restart keeps the live code");
    for _ in 1..CODE_ATTEMPTS {
        assert_eq!(claim(&"b".repeat(43), now), Claim::Invalid);
    }
    assert_eq!(claim(&first, now), Claim::RateLimited);
    let FirstStart::Issued(second) = start(now + 2) else {
        panic!("a used-up code is replaced")
    };
    assert!(matches!(claim(&second, now + 3), Claim::Success(_)));
    assert_eq!(start(now + 4), FirstStart::Owned);
    assert_eq!(start(now + CODE_SECONDS * 2), FirstStart::Owned);
}

#[test]
fn a_folder_counts_as_a_library_and_ai_is_optional() {
    use wordperch_accounts::household::{self, Change};
    let (_dir, store) = store();
    let read = || store.read(household::progress).unwrap();
    let change = |step: &str, action: &str| {
        let change = Change {
            step: Some(step.to_owned()),
            action: action.to_owned(),
        };
        store.write(|tx| household::change(tx, &change))
    };
    let run = |sql: &str| {
        store
            .write(|tx| Ok::<_, wordperch_accounts::Error>(tx.execute(sql, [])?))
            .unwrap();
    };
    assert_eq!(read().ai, "todo");
    assert!(change("ai", "done").is_err(), "only a connected account finishes it");
    assert_eq!(change("ai", "skip").unwrap().ai, "skipped");
    assert_eq!(change("ai", "resume").unwrap().ai, "todo");
    assert_eq!(change("library", "skip").unwrap().ai, "todo", "it needs no library");
    run("INSERT INTO library_connection(id,base_url,saved_provider) VALUES('member-a','Books','managed')");
    run(
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at) \
         VALUES('member-a','a','Books','managed',1,X'',1)",
    );
    let progress = change("library", "resume").unwrap();
    assert_eq!(progress.steps.get(1).map(|s| s.state), Some("done"));
    assert_eq!(progress.next, Some("preview"));
    assert!(progress.found.is_none());
    run("INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES('r','ada',randomblob(32),1,1)");
    run(
        "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,state,created_at,updated_at) \
         VALUES('h','r','intelligence','codex','oauth',X'00','needs_relink',1,1)",
    );
    assert_eq!(read().ai, "todo");
    run("UPDATE reader_credential SET state='linked'");
    assert_eq!(read().ai, "done");
    assert_eq!(read().steps.len(), 5, "clients that know five steps still see five");
}

#[test]
fn setup_choices_saved_by_an_older_server_still_read() {
    use wordperch_accounts::household;
    let (_dir, store) = store();
    library(&store);
    store
        .write(|tx| {
            Ok::<_, wordperch_accounts::Error>(tx.execute(
                "INSERT INTO server_setting(name,value) VALUES('setup_progress',?)",
                [r#"{"skipped":["invite"],"seen":["preview"],"dismissed":true}"#],
            )?)
        })
        .unwrap();
    let progress = store.read(household::progress).unwrap();
    let states: Vec<_> = progress.steps.iter().map(|s| s.state).collect();
    assert_eq!(states, ["done", "done", "done", "skipped", "todo"]);
    assert_eq!((progress.ai, progress.dismissed), ("todo", true));
}

#[test]
fn setup_tracks_the_household() {
    use wordperch_accounts::household::{self, Change};
    let (_dir, store) = store();
    let states = |p: &household::Progress| p.steps.iter().map(|s| s.state).collect::<Vec<_>>();
    let progress = store.read(household::progress).unwrap();
    assert_eq!(states(&progress), ["done", "todo", "todo", "todo", "todo"]);
    assert_eq!(progress.next, Some("library"));
    let change = |step: Option<&str>, action: &str| {
        let change = Change {
            step: step.map(str::to_owned),
            action: action.to_owned(),
        };
        store.write(|tx| household::change(tx, &change))
    };
    let skipped = change(Some("library"), "skip").unwrap();
    assert_eq!(states(&skipped), ["done", "skipped", "skipped", "skipped", "skipped"]);
    assert!(change(Some("owner"), "skip").is_err());
    assert!(change(Some("invite"), "done").is_err());
    library(&store);
    let resumed = change(Some("library"), "resume").unwrap();
    assert_eq!(states(&resumed), ["done", "done", "todo", "todo", "todo"]);
    let seen = change(Some("preview"), "done").unwrap();
    assert_eq!(seen.next, Some("invite"));
    let stored: String = store
        .read(|db| {
            Ok::<_, wordperch_accounts::Error>(db.query_row(
                "SELECT value FROM server_setting WHERE name='setup_progress'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stored, r#"{"skipped":[],"seen":["preview"],"dismissed":false}"#);
}
