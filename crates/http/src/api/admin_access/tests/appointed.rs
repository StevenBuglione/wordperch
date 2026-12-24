use std::collections::BTreeMap;

use rusqlite::params;
use serde_json::{Value, json};
use wordperch_accounts::admin_trust::{Appointment, appoint};
use wordperch_accounts::{local, reader, upstream};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::after_code::{Kavita, both, kavita, kavita_reader};
use super::{PHONE, SECOND};
use crate::api::signed_in::tests::{PASSWORD, Reply};

const KEPT: &str = "
    INSERT INTO library_series(id) VALUES('b1');
    INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','b1','sha','v1');
    INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('r1','e1','a.xhtml',40,3);
    INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
      VALUES('n1','r1','b1','e1','a.xhtml',1,9,'lantern','mine',1,1);
    INSERT INTO reader_bookmark(id,principal_id,book_id,edition_id,href,utf16_offset,excerpt,created_at)
      VALUES('m1','r1','b1','e1','a.xhtml',4,'by the quay',1);
    INSERT INTO reader_reading_time(principal_id,book_id,hour,millis,words) VALUES('r1','b1',480000,90000,300);
    INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,created_at,updated_at)
      VALUES('h1','r1','library','kavita','api_key',x'0102',1,1),('h2','r1','intelligence','claude','oauth',x'0304',1,1);
    INSERT INTO reader_permission(principal_id,download,upload,updated_at) VALUES('r1',1,0,1);
    INSERT INTO music_access(principal_id,source,given_at) VALUES('r1','folder',1);
    INSERT INTO ai_thread(id,principal_id,title,mode,book_id,created_at,updated_at) VALUES('t1','r1','Mara','book','b1',1,1);";

fn wanted(password: &str) -> Value {
    json!({ "username": "ada.reads", "password": password, "deviceSecret": true })
}

impl Kavita {
    async fn seen(&self) {
        let seen = self
            .house
            .call_from(PHONE, ("GET", "me/devices"), &self.phone, Value::Null)
            .await;
        assert_eq!(seen.status, 200, "{}", seen.body);
    }

    fn appoint_at(&self, at: i64) -> Appointment {
        let tx = self.house.db.unchecked_transaction().unwrap();
        let made = appoint(&tx, None, None, at).unwrap();
        tx.commit().unwrap();
        made
    }

    async fn appointed(&self) {
        self.seen().await;
        assert!(matches!(self.appoint_at(now()), Appointment::Opened { .. }));
    }

    async fn start(&self, cookies: &str, body: Value) -> Reply {
        self.house.call("POST", "me/admin/account", cookies, body).await
    }

    async fn turned_away(&self, cookies: &str, body: Value, code: &str) {
        let before = self.house.count("SELECT count(*) FROM reader_account");
        let reply = self.start(cookies, body).await;
        assert_eq!((reply.body["code"].as_str(), reply.cookie.as_str()), (Some(code), ""));
        assert_eq!(self.house.count("SELECT count(*) FROM reader_account"), before);
        assert_eq!(self.house.count("SELECT count(*) FROM admin_trusted_device"), 0);
    }

    fn everything(&self) -> BTreeMap<String, Vec<String>> {
        let db = &self.house.db;
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND sql NOT LIKE 'CREATE VIRTUAL%'")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        tables
            .into_iter()
            .map(|table| {
                let mut query = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
                let width = query.column_count();
                let rows = query
                    .query_map([], |row| {
                        (0..width)
                            .map(|i| row.get_ref(i).map(|value| format!("{value:?}")))
                            .collect::<Result<Vec<_>, _>>()
                            .map(|row| row.join("|"))
                    })
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                (table, rows)
            })
            .collect()
    }
}

#[tokio::test]
async fn an_appointed_phone_becomes_the_admin_with_only_a_new_password() {
    let home = kavita();
    home.seen().await;
    assert!(home.access(&home.phone).await.get("appointedUntil").is_none());
    home.appointed().await;
    assert_eq!(home.audited("admin-appointed"), 1);
    let offered = home.access(&home.phone).await;
    assert!(offered["appointedUntil"].as_i64().unwrap() > now() + 3500);
    assert_eq!((&offered["linked"], &offered["open"]), (&json!(false), &json!(false)));
    let made = home.start(&home.phone, wanted(PASSWORD)).await;
    assert_eq!(made.status, 200, "{}", made.body);
    assert_eq!(made.cookie, home.phone, "the same sign-in goes on");
    assert_eq!(made.body["recoveryCode"].as_str().unwrap().len(), 43);
    for action in ["admin-account-linked", "admin-device-trusted"] {
        assert_eq!(home.audited(action), 1, "{action}");
    }
    let after = home.access(&home.phone).await;
    assert_eq!(
        (
            &after["linked"],
            &after["trusted"],
            &after["password"],
            &after["unclaimed"]
        ),
        (&json!(true), &json!(true), &json!(true), &json!(false))
    );
    assert!(after.get("appointedUntil").is_none());
    for proof in [
        json!({ "deviceSecret": made.body["deviceSecret"] }),
        json!({ "password": PASSWORD }),
    ] {
        let opened = home.house.call("POST", "me/admin/open", &home.phone, proof).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        let readers = home
            .house
            .call("GET", "admin/readers", &opened.cookie, Value::Null)
            .await;
        assert_eq!(readers.status, 200);
    }
    let me = home.house.call("GET", "me", &home.phone, Value::Null).await;
    assert_eq!(
        (
            &me.body["id"],
            &me.body["name"],
            &me.body["username"],
            &me.body["wordPerchAccount"]
        ),
        (&json!("r1"), &json!("Ada"), &json!("ada.reads"), &json!(true))
    );
    let elsewhere = home
        .house
        .call(
            "POST",
            "auth/wordperch",
            "",
            json!({ "username": "ada.reads", "password": PASSWORD }),
        )
        .await;
    assert_eq!((elsewhere.status, &elsewhere.body["id"]), (200, &json!("r1")));
}

#[tokio::test]
async fn nothing_the_reader_has_moves_or_disappears() {
    let home = kavita();
    home.house.db.execute_batch(KEPT).unwrap();
    home.appointed().await;
    let session = verifier(home.phone.split('=').nth(1).unwrap());
    home.house
        .db
        .execute(
            "INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,created_at,updated_at)
             VALUES('r1','d1',?,'iPhone','relay','https://push.test/1',0,1,1)",
            [session.as_slice()],
        )
        .unwrap();
    home.house
        .db
        .execute("UPDATE session_device SET chosen_name='Pocket'", [])
        .unwrap();
    let before = home.everything();
    let made = home.start(&home.phone, wanted(PASSWORD)).await;
    assert_eq!(made.status, 200, "{}", made.body);
    let after = home.everything();
    let changed: Vec<&str> = before
        .iter()
        .filter(|(table, rows)| after[*table] != **rows)
        .map(|(table, _)| table.as_str())
        .collect();
    assert_eq!(
        changed,
        [
            "account_session",
            "admin_account",
            "admin_approval",
            "admin_trusted_device",
            "installation_audit",
            "reader_account",
            "reader_session",
        ]
    );
    assert_eq!(after["reader_session"].len(), 1);
    let devices = home.house.devices(&home.phone).await;
    assert_eq!(devices.len(), 1, "one phone, not two");
    assert_eq!(
        (&devices[0]["name"], &devices[0]["current"]),
        (&json!("Pocket"), &json!(true))
    );
}

#[tokio::test]
async fn kavita_books_stay_open_and_a_rejected_key_no_longer_signs_the_phone_out() {
    let home = kavita();
    home.appointed().await;
    let token = home.phone.split('=').nth(1).unwrap();
    let db = &home.house.db;
    let sources = || {
        let grant = local::profile(db, Some(token), now()).unwrap();
        let all = reader::sources(db, &grant, now()).unwrap();
        assert_eq!(reader::source_for(db, &grant, now()).unwrap(), all.first().cloned());
        all
    };
    assert_eq!(sources(), ["c1"]);
    assert_eq!(home.start(&home.phone, wanted(PASSWORD)).await.status, 200);
    assert_eq!(sources(), ["c1"]);
    let tx = db.unchecked_transaction().unwrap();
    let grant = local::profile(&tx, Some(token), now()).unwrap();
    let linked = upstream::of_grant(&tx, &grant).unwrap();
    upstream::key_rejected(&tx, &linked, now()).unwrap();
    tx.commit().unwrap();
    assert_eq!(sources(), Vec::<String>::new());
    let me = home.house.call("GET", "me", &home.phone, Value::Null).await;
    assert_eq!((me.status, &me.body["libraryAvailable"]), (200, &json!(false)));
    assert_eq!(home.access(&home.phone).await["trusted"], true);
}

#[tokio::test]
async fn an_appointment_helps_only_the_sign_in_it_was_made_for() {
    let home = kavita();
    let before = home.phone.clone();
    home.turned_away(&before, wanted(PASSWORD), "admin_not_appointed").await;
    home.appointed().await;
    let bob = kavita_reader(&home.house, "r2", "Bob", "b");
    let other = "o".repeat(43);
    home.house
        .db
        .execute(
            "INSERT INTO reader_session VALUES(?,'r1',?)",
            params![verifier(&other).as_slice(), now() + 3600],
        )
        .unwrap();
    let other = format!("wordperch-reader={other}");
    for (cookie, code) in [
        (bob.clone(), "admin_not_appointed"),
        (other, "admin_not_appointed"),
        (both(&bob, &home.house.owner), "admin_not_appointed"),
        (
            home.phone.replace("wordperch-reader", "wordperch-display"),
            "sign_in_required",
        ),
        (String::new(), "sign_in_required"),
    ] {
        assert!(home.access(&cookie).await.get("appointedUntil").is_none());
        home.turned_away(&cookie, wanted(PASSWORD), code).await;
    }
    let elsewhere = home.house.elsewhere("POST", "me/admin/account", &home.phone).await;
    assert_eq!(
        (elsewhere.status, &elsewhere.body["code"]),
        (403, &json!("untrusted_origin"))
    );
    let key = home.house.owner_key().await;
    let keyed = home.house.with_key(&key, "POST", "me/admin/account", &home.phone).await;
    assert_eq!(keyed, 403);
    let becomes = |kind: &str| {
        home.house
            .db
            .execute("UPDATE session_device SET kind=? WHERE kind IN ('phone','tv')", [kind])
            .unwrap();
    };
    becomes("tv");
    home.turned_away(&home.phone, wanted(PASSWORD), "permission_denied")
        .await;
    becomes("phone");
    let made = home.start(&home.phone, wanted(PASSWORD)).await;
    assert_eq!(made.status, 200, "none of those used it up: {}", made.body);
}

#[tokio::test]
async fn an_appointment_ends_by_time_use_sign_out_or_another_admin() {
    let expired = kavita();
    expired.seen().await;
    expired.appoint_at(now() - 3601);
    assert!(expired.access(&expired.phone).await.get("appointedUntil").is_none());
    expired
        .turned_away(&expired.phone, wanted(PASSWORD), "admin_not_appointed")
        .await;

    let used = kavita();
    used.appointed().await;
    assert_eq!(used.start(&used.phone, wanted(PASSWORD)).await.status, 200);
    let again = used.start(&used.phone, wanted(PASSWORD)).await;
    assert_eq!(again.body["code"], "admin_not_appointed");
    let owner = used
        .house
        .call("POST", "me/admin/open", &used.phone, json!({ "password": PASSWORD }))
        .await
        .cookie;
    let unlinked = used
        .house
        .call("DELETE", "admin/link", &both(&used.phone, &owner), Value::Null)
        .await;
    assert_eq!(unlinked.status, 204);
    let later = used.start(&used.phone, wanted(PASSWORD)).await;
    assert_eq!(later.body["code"], "admin_not_appointed");

    let left = kavita();
    left.appointed().await;
    let out = left.house.call("POST", "auth/logout", &left.phone, Value::Null).await;
    assert!(out.status < 300, "{}", out.body);
    left.turned_away(&left.phone, wanted(PASSWORD), "sign_in_required")
        .await;
    assert_eq!(left.house.count("SELECT count(*) FROM admin_approval"), 0);

    let taken = kavita();
    taken.appointed().await;
    let carol = taken.house.enroll("carol", SECOND).await;
    let linked = taken
        .house
        .call(
            "POST",
            "admin/link",
            &both(&carol, &taken.house.owner),
            json!({ "password": PASSWORD, "deviceSecret": false }),
        )
        .await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    let late = taken.start(&taken.phone, wanted(PASSWORD)).await;
    assert_eq!(late.body["code"], "admin_not_appointed");
    assert_eq!(taken.house.count("SELECT count(*) FROM admin_approval"), 0);
}

#[tokio::test]
async fn a_mistyped_name_or_password_leaves_the_appointment_open() {
    let home = kavita();
    home.appointed().await;
    home.house.enroll("carol", SECOND).await;
    let named = |name: &str| json!({ "username": name, "password": PASSWORD, "deviceSecret": true });
    for (body, code) in [
        (wanted("too short"), "invalid_account_password"),
        (named("a b"), "invalid_account_name"),
        (named("Carol"), "account_exists"),
        (json!({ "username": "ada" }), "invalid_account_request"),
    ] {
        home.turned_away(&home.phone, body, code).await;
    }
    assert_eq!(home.start(&home.phone, wanted(PASSWORD)).await.status, 200);
}

#[tokio::test]
async fn a_server_code_gives_the_same_page_the_same_proof() {
    let home = kavita();
    home.seen().await;
    let owner = home.redeem(&home.phone, "c", false).await;
    let here = both(&home.phone, &owner);
    let coded = |password: &str| {
        let mut body = wanted(password);
        body["afterCode"] = json!(true);
        body
    };
    home.turned_away(&here, wanted(PASSWORD), "admin_not_appointed").await;
    home.turned_away(&home.phone, coded(PASSWORD), "admin_code_needed")
        .await;
    home.turned_away(
        &both(&home.phone, &home.house.owner),
        coded(PASSWORD),
        "admin_code_needed",
    )
    .await;
    home.turned_away(&here, coded("short"), "invalid_account_password")
        .await;
    let made = home.start(&here, coded(PASSWORD)).await;
    assert_eq!(made.status, 200, "a mistake doesn't use the code up: {}", made.body);
    let after = home.access(&here).await;
    assert_eq!(
        (&after["linked"], &after["trusted"], &after["open"], &after["afterCode"]),
        (&json!(true), &json!(true), &json!(true), &json!(false))
    );
    let again = home.start(&here, coded(PASSWORD)).await;
    assert_eq!(again.body["code"], "admin_code_needed");
}

#[tokio::test]
async fn a_server_code_entered_anywhere_withdraws_an_appointment() {
    let home = kavita();
    home.appointed().await;
    home.redeem("", "c", false).await;
    home.turned_away(&home.phone, wanted(PASSWORD), "admin_not_appointed")
        .await;
}
