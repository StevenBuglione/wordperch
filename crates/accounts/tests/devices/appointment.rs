use rusqlite::params;
use wordperch_accounts::admin_trust::{self, Appointment, SignedInPhone, appoint};
use wordperch_accounts::{Error, owner};
use wordperch_crypto::tokens::verifier;
use wordperch_store::Store;

use super::admin::{confirmed, owner_signs_in};
use super::{NOW, arrived, count, enrolled, store};

fn reads(store: &Store, id: &str, name: &str) {
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT OR IGNORE INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://kavita.test');
                 INSERT OR IGNORE INTO library_active_source VALUES(1,'c1');",
            )?;
            tx.execute(
                "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,key_in_vault)
                 VALUES(?1,'c1',?1,?2,randomblob(32),1,1)",
                params![id, name],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
}

fn signs_in(store: &Store, reader: &str, letter: char, kind: &str, name: &str, at: i64) -> String {
    let token = letter.to_string().repeat(43);
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO reader_session VALUES(?,?,?)",
                params![verifier(&token).as_slice(), reader, NOW + 9_000],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let device = arrived(store, &token, kind, name).device;
    store
        .write(|tx| {
            tx.execute(
                "UPDATE session_device SET last_active_at=? WHERE id=?",
                params![at, device],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    device
}

fn asked(store: &Store, reader: Option<&str>, phone: Option<&str>) -> Appointment {
    store.write(|tx| appoint(tx, reader, phone, NOW)).unwrap()
}

fn phone(id: &str, name: &str, at: i64) -> SignedInPhone {
    SignedInPhone {
        id: id.to_owned(),
        name: Some(name.to_owned()),
        last_active_at: Some(at),
    }
}

const OPEN: &str = "SELECT count(*) FROM admin_approval WHERE state='approved'";

#[test]
fn the_only_reader_and_the_only_phone_are_chosen() {
    let (_dir, store) = store();
    assert_eq!(asked(&store, None, None), Appointment::NoOwner);
    owner_signs_in(&store, false);
    assert_eq!(asked(&store, None, None), Appointment::NoReader);
    reads(&store, "r1", "Ada");
    assert_eq!(asked(&store, None, None), Appointment::NoPhone("Ada".to_owned()));
    signs_in(&store, "r1", 't', "tv", "Living room", NOW);
    signs_in(&store, "r1", 'b', "browser", "Safari", NOW);
    assert_eq!(asked(&store, None, None), Appointment::NoPhone("Ada".to_owned()));
    let id = signs_in(&store, "r1", 'p', "phone", "Pocket", NOW - 60);
    let opened = Appointment::Opened {
        reader: "Ada".to_owned(),
        phone: phone(&id, "Pocket", NOW - 60),
    };
    assert_eq!(asked(&store, None, None), opened);
    assert_eq!(asked(&store, Some("ada"), Some("pocket")), opened);
    assert_eq!(count(&store, OPEN), 1, "a second run replaces the first");
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM installation_audit WHERE action='admin-appointed'"
        ),
        2
    );
    assert_eq!(count(&store, "SELECT count(*) FROM admin_account"), 0);
}

#[test]
fn several_readers_or_phones_need_a_choice_and_open_nothing() {
    let (_dir, store) = store();
    owner_signs_in(&store, false);
    reads(&store, "r1", "Ada");
    reads(&store, "r2", "Bob");
    let first = signs_in(&store, "r1", 'p', "phone", "iPhone", NOW - 60);
    let second = signs_in(&store, "r1", 'q', "phone", "iPhone", NOW - 9_000);
    let both = vec![phone(&first, "iPhone", NOW - 60), phone(&second, "iPhone", NOW - 9_000)];
    let names = vec!["Ada".to_owned(), "Bob".to_owned()];
    assert_eq!(asked(&store, None, None), Appointment::ChooseReader(names));
    assert_eq!(
        asked(&store, Some("Eve"), None),
        Appointment::UnknownReader("Eve".to_owned())
    );
    let choose = Appointment::ChoosePhone {
        reader: "Ada".to_owned(),
        phones: both.clone(),
    };
    assert_eq!(asked(&store, Some("Ada"), None), choose);
    assert_eq!(asked(&store, Some("Ada"), Some("iphone")), choose);
    let unknown = Appointment::UnknownPhone {
        reader: "Ada".to_owned(),
        phones: both,
    };
    assert_eq!(asked(&store, Some("Ada"), Some("Pocket")), unknown);
    assert_eq!(count(&store, OPEN), 0);
    let chosen = asked(&store, Some("Ada"), Some(&second));
    assert!(matches!(chosen, Appointment::Opened { phone, .. } if phone.id == second));
}

#[test]
fn it_refuses_an_admin_and_a_reader_with_a_password() {
    let (_dir, store) = store();
    let owner = owner_signs_in(&store, false);
    let (token, _) = enrolled(&store, "ada");
    let principal = arrived(&store, &token, "phone", "Pocket").principal;
    reads(&store, "r2", "Bob");
    signs_in(&store, "r2", 'b', "phone", "Bob's", NOW);
    assert_eq!(
        asked(&store, Some("ada"), None),
        Appointment::HasPassword("ada".to_owned())
    );
    store
        .write(|tx| {
            let here = confirmed(&principal, &token);
            admin_trust::link(tx, Some(&owner), Some(&token), &here, true, NOW)
        })
        .unwrap();
    assert_eq!(
        asked(&store, Some("ada"), None),
        Appointment::AlreadyAdmin("ada".to_owned())
    );
    assert_eq!(
        asked(&store, Some("Bob"), None),
        Appointment::AnotherAdmin("ada".to_owned())
    );
    assert_eq!(count(&store, OPEN), 0);
}

#[test]
fn an_appointment_is_never_an_answer_to_a_trust_request() {
    let (_dir, store) = store();
    owner_signs_in(&store, false);
    reads(&store, "r1", "Ada");
    signs_in(&store, "r1", 'p', "phone", "Pocket", NOW);
    asked(&store, None, None);
    let token = "p".repeat(43);
    let id: String = store
        .read(|db| Ok::<_, Error>(db.query_row("SELECT id FROM admin_approval", [], |row| row.get(0))?))
        .unwrap();
    let finished = store.write(|tx| admin_trust::finish(tx, Some(&token), &id, true, NOW));
    assert!(matches!(finished, Err(Error::Failure("permission_denied"))));
    let access = store.read(|db| admin_trust::access(db, Some(&token), NOW)).unwrap();
    assert_eq!((access.approval, access.appointed_until), (None, Some(NOW + 3600)));
    owner_signs_in(&store, true);
    assert_eq!(count(&store, OPEN), 0, "a recovery code withdraws it");
    assert!(store.read(owner::name).unwrap().is_some());
}
