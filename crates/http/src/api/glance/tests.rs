use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_store::now;

use crate::api::signed_in::tests::{From, House};

const DAY: i64 = 86_400;

fn nightly() -> House {
    let mut house = House::new();
    let server = Arc::get_mut(&mut house.server).unwrap();
    server.config.upkeep.nightly_backups = true;
    house
}

async fn glance(house: &House) -> Value {
    let reply = house.call("GET", "admin/glance", &house.owner, Value::Null).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body
}

fn job(house: &House, id: &str, subject: &str, state: &str, finished: Option<i64>) {
    house
        .db
        .execute(
            "INSERT INTO server_job(id, kind, subject, title, state, position, created_at, finished_at)
             VALUES(?1, 'backup', ?2, 'Back up', ?3, 1, 1, ?4)",
            rusqlite::params![id, subject, state, finished],
        )
        .unwrap();
}

#[tokio::test]
async fn a_new_server_says_only_what_it_knows() {
    let house = House::new();
    let told = glance(&house).await;
    assert_eq!(told["alerts"], json!([]));
    assert_eq!(told["people"], 0);
    assert_eq!(told["messages"], 0);
    assert_eq!(told["musicFolders"], Value::Null);
    assert_eq!(told["backups"]["running"], false);
    assert_eq!(told["backups"]["last"], Value::Null);
    assert_eq!(told["backups"]["next"], Value::Null, "nightly backups are off");
    assert_eq!(told["backups"]["missedNights"], Value::Null);
    assert!((told["clock"]["now"].as_i64().unwrap() - now()).abs() < 60);
    assert!(told["clock"]["offset"].as_i64().unwrap().abs() <= 18 * 3_600);
}

#[tokio::test]
async fn it_counts_people_invitations_and_unread_messages() {
    let house = House::new();
    house
        .db
        .execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
                 VALUES('ada', 'c1', 5, 'Ada', x'00', 1);
             INSERT INTO reader_feedback(id, principal_id, reader_name, kind, body, state, created_at)
                 VALUES('one', 'ada', 'Ada', 'idea', 'Larger type', 'new', 1),
                       ('two', 'ada', 'Ada', 'idea', 'A clock', 'read', 1);",
        )
        .unwrap();
    for (byte, name, reader, expires) in [
        (1_u8, "mira", None, now() + DAY),
        (2, "late", None, now() - 1),
        (3, "ada", Some("ada"), now() + DAY),
    ] {
        house
            .db
            .execute(
                "INSERT INTO account_invitation(verifier, username, existing_reader, expires_at) VALUES(?, ?, ?, ?)",
                rusqlite::params![[byte; 32].as_slice(), name, reader, expires],
            )
            .unwrap();
    }
    let told = glance(&house).await;
    assert_eq!(told["messages"], 1);
    assert_eq!(told["people"], 1);
    assert_eq!(told["invited"], 1, "a used-up time or a new password is no invitation");
    let said = told.to_string();
    for word in ["Ada", "mira", "Larger type"] {
        assert!(!said.contains(word), "{word}");
    }
}

#[tokio::test]
async fn only_an_admin_may_look() {
    let house = House::new();
    for cookie in ["", "wordperch-owner=nobody"] {
        let reply = house.call("GET", "admin/glance", cookie, Value::Null).await;
        assert!(matches!(reply.status, 401 | 403), "{}", reply.status);
        assert!(reply.body.get("alerts").is_none());
    }
    let reader = house.enroll("mira", From::App("phone", "Test phone")).await;
    let reply = house.call("GET", "admin/glance", &reader, Value::Null).await;
    assert_eq!(reply.status, 403, "{}", reply.body);
}

#[tokio::test]
async fn a_deleted_backup_leaves_no_missed_night() {
    let house = nightly();
    job(&house, "done", "server", "done", Some(now() - 60));
    let told = glance(&house).await;
    assert_eq!(told["backups"]["last"], Value::Null, "its files are gone");
    assert_eq!(told["backups"]["missedNights"], 0, "the server did back up");
}

#[tokio::test]
async fn a_backup_being_made_is_told() {
    let house = nightly();
    job(&house, "now", "nightly", "running", None);
    let told = glance(&house).await;
    assert_eq!(told["backups"]["running"], true);
    let next = told["backups"]["next"].as_i64().unwrap();
    assert!(next > now() + 12 * 3_600, "the one after this");
}
