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
    assert!(
        told.get("problems").is_none(),
        "records of the past are no open problem"
    );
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
    house.enroll("Ada", From::App("phone", "Test phone")).await;
    let ada: String = house
        .db
        .query_row("SELECT id FROM library_reader", [], |row| row.get(0))
        .unwrap();
    house
        .db
        .execute(
            "INSERT INTO reader_feedback(id, principal_id, reader_name, kind, body, state, created_at)
                 VALUES('one', ?1, 'Ada', 'idea', 'Larger type', 'new', 1),
                       ('two', ?1, 'Ada', 'idea', 'A clock', 'read', 1)",
            [&ada],
        )
        .unwrap();
    for (byte, name, reader, expires) in [
        (1_u8, "mira", None, now() + DAY),
        (2, "late", None, now() - 1),
        (3, "Ada", Some(ada.as_str()), now() + DAY),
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
    assert_eq!(told["devices"], Value::Null, "a server code is no device");
    assert_eq!(told["people"], 1);
    assert_eq!(told["invited"], 1, "a used-up time or a new password is no invitation");
    let said = told.to_string();
    for word in ["Ada", "mira", "Larger type"] {
        assert!(!said.contains(word), "{word}");
    }
}

#[tokio::test]
async fn an_open_invitation_has_a_name_until_it_is_used() {
    let house = House::new();
    let names = async || {
        let reply = house.call("GET", "admin/readers", &house.owner, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["invited"].clone()
    };
    assert_eq!(names().await, json!([]));
    let invite = json!({ "username": "Pia" });
    let reply = house
        .call("POST", "admin/account-invitations", &house.owner, invite)
        .await;
    assert_eq!(names().await, json!(["Pia"]));
    let account = json!({
        "username": "Pia",
        "password": "a long enough password",
        "invitation": reply.body["code"],
    });
    let used = house.call("POST", "auth/enroll", "", account).await;
    assert_eq!(used.status, 200, "{}", used.body);
    assert_eq!(names().await, json!([]));
    house
        .db
        .execute(
            "INSERT INTO account_invitation(verifier, username, expires_at) VALUES(?, 'Late', ?)",
            rusqlite::params![[7_u8; 32].as_slice(), now() - 1],
        )
        .unwrap();
    assert_eq!(names().await, json!([]), "its time is up");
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
