#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

#[path = "devices/appointment.rs"]
mod appointment;

#[path = "devices/admin.rs"]
mod admin;
#[path = "devices/roles.rs"]
mod roles;

use rusqlite::{Connection, params};
use wordperch_accounts::devices::{self, Agent, Described, Kind, Session};
use wordperch_accounts::{Error, local, reader};
use wordperch_accounts_api::local::Enrollment;
use wordperch_crypto::tokens::verifier;
use wordperch_store::{DATABASE_FILE, Store, migrations};

const NOW: i64 = 2_000_000;
const PASSWORD: &str = "The sun sets at the airport.";

fn migrated(db: &Connection, versions: std::ops::RangeInclusive<i32>) {
    for migration in migrations()
        .iter()
        .filter(|m| m.version.as_str().parse().is_ok_and(|v: i32| versions.contains(&v)))
    {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    migrated(&db, 0..=i32::MAX);
    db.execute(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation')",
        [],
    )
    .unwrap();
    drop(db);
    let store = Store::open(&path).unwrap();
    (dir, store)
}

fn enrolled(store: &Store, username: &str) -> (String, String) {
    let code = format!("{username:c<43}");
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO account_invitation(verifier,username,expires_at) VALUES(?,?,?)",
                params![verifier(&code).as_slice(), username, NOW + 60],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let request = Enrollment {
        username,
        password: PASSWORD,
        invitation: &code,
        reader_session: None,
    };
    let done = local::enroll(store, request, NOW).unwrap();
    (done.token, done.recovery_code)
}

fn arrived(store: &Store, token: &str, kind: &str, name: &str) -> devices::Arrival {
    let described = devices::describe(Agent {
        kind: Some(kind),
        name: Some(name),
        user_agent: None,
    });
    store
        .write(|tx| devices::arrived(tx, token, &[], &described, NOW))
        .unwrap()
        .unwrap()
}

fn listed(store: &Store, principal: &str, token: &str) -> Vec<devices::SignedIn> {
    store
        .read(|db| devices::list(db, principal, Some(&verifier(token)), NOW + 1))
        .unwrap()
}

fn count(store: &Store, sql: &str) -> i64 {
    store
        .read(|db| Ok::<_, Error>(db.query_row(sql, [], |row| row.get(0))?))
        .unwrap()
}

fn paired_tv(store: &Store, principal: &str, id: &str, name: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,?)",
                params![id, principal, name, verifier(id).as_slice(), NOW + 1000, NOW],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

fn alerts_for(store: &Store, principal: &str, token: &str, device: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,created_at,updated_at)
                 VALUES(?,?,?,?,'relay',?,0,?,?)",
                params![principal, device, verifier(token).as_slice(), device, device, NOW, NOW],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_sign_in_from_before_devices_were_named_stays_signed_in_and_reads_as_unknown_until_used() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    migrated(&db, 0..=94);
    let token = "t".repeat(43);
    db.execute_batch(
        "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://kavita.test');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
         VALUES('r1','c1','7','Reader',x'01',1);",
    )
    .unwrap();
    db.execute(
        "INSERT INTO reader_session VALUES(?,'r1',?)",
        params![verifier(&token).as_slice(), NOW + 1000],
    )
    .unwrap();
    migrated(&db, 95..=i32::MAX);
    assert_eq!(reader::grant(&db, Some(&token), "c1", NOW).unwrap().id, "r1");
    let found = devices::list(&db, "r1", None, NOW).unwrap();
    assert_eq!(found.len(), 1);
    let old = found.first().unwrap();
    assert_eq!(
        (old.name.as_deref(), old.kind, old.last_active_at),
        (None, Kind::Unknown, None)
    );
    assert_eq!(old.id.len(), 36);
    assert!(devices::due(&db, &token, false, NOW).unwrap());
}

#[test]
fn every_new_sign_in_has_a_device_and_activity_is_written_at_most_every_few_minutes() {
    let (_dir, store) = store();
    let (token, _) = enrolled(&store, "ada");
    let arrival = arrived(&store, &token, "phone", "Ada\u{2019}s iPhone");
    assert!(!arrival.others);
    let due = |after| store.read(|db| devices::due(db, &token, false, NOW + after)).unwrap();
    assert!(!due(devices::ACTIVE_SECONDS - 1));
    assert!(due(devices::ACTIVE_SECONDS));
    assert!(!store.read(|db| devices::due(db, &"x".repeat(43), false, NOW)).unwrap());
    store
        .write(|tx| devices::active(tx, &token, false, &Described::default(), NOW + 400))
        .unwrap();
    let devices = listed(&store, &arrival.principal, &token);
    let phone = devices.first().unwrap();
    assert_eq!(phone.name.as_deref(), Some("Ada\u{2019}s iPhone"));
    assert_eq!((phone.kind, phone.last_active_at), (Kind::Phone, Some(NOW + 400)));
    assert!(phone.current);
}

#[test]
fn a_reader_renames_only_their_own_devices_and_the_chosen_name_stays() {
    let (_dir, store) = store();
    let (ada, _) = enrolled(&store, "ada");
    let (bob, _) = enrolled(&store, "bob");
    let phone = arrived(&store, &ada, "phone", "iPhone");
    let other = arrived(&store, &bob, "phone", "Bob\u{2019}s phone");
    paired_tv(&store, &phone.principal, "tv-1", "TV");
    let rename = |id: &str, name: &str| store.write(|tx| devices::rename(tx, &phone.principal, id, name, NOW));
    rename(&phone.device, "  Reading phone ").unwrap();
    rename("tv-1", "Living room").unwrap();
    for id in [other.device.as_str(), "missing"] {
        assert!(matches!(rename(id, "Mine"), Err(Error::Failure("device_not_found"))));
    }
    for name in ["", "  ", "a\nb", "\u{202e}x", &"n".repeat(61)] {
        assert!(matches!(
            rename(&phone.device, name),
            Err(Error::Failure("invalid_device_name"))
        ));
    }
    let described = Described {
        kind: Kind::Phone,
        name: Some("iPhone 18".to_owned()),
    };
    store
        .write(|tx| devices::active(tx, &ada, false, &described, NOW + 1))
        .unwrap();
    let names: Vec<_> = listed(&store, &phone.principal, &ada)
        .into_iter()
        .map(|d| (d.name.unwrap(), d.kind, d.current))
        .collect();
    assert_eq!(
        names,
        [
            ("Reading phone".to_owned(), Kind::Phone, true),
            ("Living room".to_owned(), Kind::Tv, false)
        ]
    );
}

#[test]
fn signing_out_one_device_ends_only_that_session_with_its_alerts() {
    let (_dir, store) = store();
    let (phone, _) = enrolled(&store, "ada");
    let tablet = local::login(&store, "ada", PASSWORD, NOW).unwrap();
    let here = arrived(&store, &phone, "phone", "iPhone");
    let there = arrived(&store, &tablet, "tablet", "iPad");
    assert!(there.others);
    alerts_for(&store, &here.principal, &phone, "push-phone");
    alerts_for(&store, &here.principal, &tablet, "push-tablet");
    let (bob, _) = enrolled(&store, "bob");
    let stranger = arrived(&store, &bob, "phone", "Bob");
    assert!(matches!(
        store.write(|tx| devices::end(tx, &stranger.principal, &there.device, NOW)),
        Err(Error::Failure("device_not_found"))
    ));
    let ended = store
        .write(|tx| devices::end(tx, &here.principal, &there.device, NOW))
        .unwrap();
    assert_eq!(ended, Some(verifier(&tablet)));
    let state = |token: &str| store.read(|db| devices::session(db, token, NOW)).unwrap();
    assert_eq!(state(&tablet), Session::SignedOutRemotely);
    assert_eq!(state(&phone), Session::SignedIn);
    assert_eq!(state(&bob), Session::SignedIn);
    assert_eq!(state(&"z".repeat(43)), Session::SignedOut);
    assert_eq!(state("short"), Session::SignedOut);
    assert_eq!(count(&store, "SELECT count(*) FROM push_device"), 1);
    assert_eq!(
        count(&store, "SELECT count(*) FROM push_device WHERE device_id='push-phone'"),
        1
    );
}

#[test]
fn a_device_that_signs_itself_out_is_not_told_it_was_signed_out_elsewhere() {
    let (_dir, store) = store();
    let (token, _) = enrolled(&store, "ada");
    store.write(|tx| reader::sign_out(tx, &token)).unwrap();
    assert_eq!(
        store.read(|db| devices::session(db, &token, NOW)).unwrap(),
        Session::SignedOut
    );
}

#[test]
fn a_sign_in_that_ran_out_or_was_closed_is_not_told_it_was_signed_out_elsewhere() {
    let (dir, store) = store();
    let (ada, _) = enrolled(&store, "ada");
    let (bob, _) = enrolled(&store, "bob");
    drop(store);
    let store = Store::open(dir.path().join(DATABASE_FILE)).unwrap();
    let state = |token: &str, at: i64| store.read(|db| devices::session(db, token, at)).unwrap();
    assert_eq!(state(&ada, NOW), Session::SignedIn);
    assert_eq!(state(&ada, NOW + reader::COOKIE_SECONDS * 2), Session::SignedOut);
    store
        .write(|tx| {
            tx.execute(
                "DELETE FROM reader_session WHERE verifier=?",
                [verifier(&bob).as_slice()],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    assert_eq!(state(&bob, NOW), Session::SignedOut);
}

#[test]
fn signing_out_the_others_keeps_this_device_and_other_readers() {
    let (_dir, store) = store();
    let (phone, _) = enrolled(&store, "ada");
    let tablet = local::login(&store, "ada", PASSWORD, NOW).unwrap();
    let (bob, _) = enrolled(&store, "bob");
    let ada = arrived(&store, &phone, "phone", "iPhone").principal;
    let bobs = arrived(&store, &bob, "phone", "Bob").principal;
    paired_tv(&store, &ada, "tv-ada", "TV");
    paired_tv(&store, &bobs, "tv-bob", "TV");
    let ended = store
        .write(|tx| devices::end_others(tx, &ada, &verifier(&phone), NOW))
        .unwrap();
    assert_eq!(ended, [verifier(&tablet)]);
    assert_eq!(listed(&store, &ada, &phone).len(), 1);
    assert_eq!(listed(&store, &bobs, &bob).len(), 2);
    let everywhere = local::login(&store, "ada", PASSWORD, NOW).unwrap();
    store.write(|tx| local::revoke(tx, &everywhere, NOW)).unwrap();
    let state = |token: &str| store.read(|db| devices::session(db, token, NOW)).unwrap();
    assert_eq!(state(&phone), Session::SignedOutRemotely);
    assert_eq!(state(&everywhere), Session::SignedOut);
}

#[test]
fn a_browser_that_signs_in_again_replaces_its_own_earlier_sign_in_only() {
    let (_dir, store) = store();
    let (first, _) = enrolled(&store, "ada");
    let (bob, _) = enrolled(&store, "bob");
    let second = local::login(&store, "ada", PASSWORD, NOW).unwrap();
    let browser = Described {
        kind: Kind::Browser,
        name: None,
    };
    let sign_in = |token: &str, replaced: &str| {
        store
            .write(|tx| devices::arrived(tx, token, &[verifier(replaced)], &browser, NOW))
            .unwrap()
            .unwrap()
    };
    assert!(!sign_in(&second, &first).others);
    let state = |token: &str| store.read(|db| devices::session(db, token, NOW)).unwrap();
    assert_eq!(state(&first), Session::SignedOut);
    let third = local::login(&store, "ada", PASSWORD, NOW).unwrap();
    assert!(sign_in(&third, &bob).others);
    assert_eq!(state(&bob), Session::SignedIn);
}
