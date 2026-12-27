use rusqlite::params;
use serde_json::{Value, json};
use wordperch_contract::operations;
use wordperch_crypto::tokens::verifier;
use wordperch_library_api::inbox::told::By;
use wordperch_permissions_api::Role;
use wordperch_store::now;

use super::{Change, every_admin_ended, post};
use crate::Tested;
use crate::api::signed_in::tests::{From, House, PASSWORD, Reply};

const ADAS: From<'static> = From::App("phone", "Ada");
const PHONE: From<'static> = From::App("phone", "Bob%E2%80%99s%20phone");
const TABLET: From<'static> = From::App("tablet", "Bob%E2%80%99s%20tablet");
const STRANGER: From<'static> = From::App("phone", "Someone%27s%20phone");
const OTHER_PASSWORD: &str = "Quite another barge on the canal";
const NEW_CODE: &str = "New sign-in code for your account";

struct Family {
    house: House,
    ada: String,
    adas: String,
    bob: String,
    bobs: String,
}

async fn family() -> Family {
    let house = House::new();
    house.library();
    let phone = house.enroll("Ada", ADAS).await;
    let link = json!({ "password": PASSWORD, "deviceSecret": true });
    let linked = house
        .call("POST", "admin/link", &format!("{phone}; {}", house.owner), link)
        .await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    let opened = house
        .call("POST", "me/admin/open", &phone, json!({ "password": PASSWORD }))
        .await;
    assert_eq!(opened.status, 200, "{}", opened.body);
    let bob = house.enroll("bob", PHONE).await;
    let id = |name: &str| -> String {
        house
            .db
            .query_row(
                "SELECT principal_id FROM reader_account WHERE username=?",
                [name],
                |r| r.get(0),
            )
            .unwrap()
    };
    Family {
        ada: format!("{phone}; {}", opened.cookie),
        adas: id("Ada"),
        bobs: id("bob"),
        bob,
        house,
    }
}

impl Family {
    async fn code(&self, cookies: &str) -> Reply {
        let asked = json!({ "readerId": self.bobs });
        self.house
            .call("POST", "admin/account-invitations", cookies, asked)
            .await
    }

    async fn make(&self, cookies: &str, id: &str, role: &str) -> Reply {
        let path = format!("admin/readers/{id}/role");
        self.house.call("PUT", &path, cookies, json!({ "role": role })).await
    }

    async fn notices(&self, from: From<'_>, cookie: &str) -> Vec<Value> {
        let mut items = self.house.inbox(from, cookie).await;
        items.retain(|item| !item["title"].as_str().unwrap().starts_with("New sign-in to"));
        items
    }

    fn kept(&self, principal: &str) -> Vec<(String, String)> {
        self.house
            .db
            .prepare("SELECT title,body FROM reader_inbox_item WHERE principal_id=? AND source GLOB 'account:*' ORDER BY created_at,rowid")
            .unwrap()
            .query_map([principal], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    async fn seen(&self, from: From<'_>, cookie: &str) {
        let reply = self
            .house
            .call_from(from, ("POST", "me/inbox/seen"), cookie, Value::Null)
            .await;
        assert_eq!(reply.status, 204, "{}", reply.body);
    }
}

#[tokio::test]
async fn a_new_code_tells_the_person_who_made_it_and_when() {
    let family = family().await;
    let before = now();
    let made = family.code(&family.ada).await;
    assert_eq!(made.status, 200, "{}", made.body);
    let told = family.notices(PHONE, &family.bob).await;
    assert_eq!(told.len(), 1, "{told:?}");
    let notice = &told[0];
    assert_eq!(
        (&notice["kind"], &notice["title"], &notice["unread"]),
        (&json!("security"), &json!(NEW_CODE), &json!(true))
    );
    let body = notice["body"].as_str().unwrap();
    assert!(
        body.starts_with("Ada made a new sign-in code for your account."),
        "{body}"
    );
    assert!(notice["deviceId"].is_null(), "it names no device to sign out");
    assert!((before..=now()).contains(&notice["at"].as_i64().unwrap()));
    assert!(!body.contains(made.body["code"].as_str().unwrap()));
    let spanish = |reply: &Reply| {
        let items = reply.body["items"].as_array().unwrap().clone();
        let mut titles: Vec<String> = items
            .iter()
            .map(|item| item["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();
        titles
    };
    let asked = ("GET", "me/inbox");
    let read = family
        .house
        .call_from(From::InSpanish, asked, &family.bob, Value::Null)
        .await;
    let heading = "Nuevo código para entrar en tu cuenta";
    assert!(spanish(&read).iter().any(|title| title == heading), "{}", read.body);
    let older = "UPDATE reader_inbox_item SET facts=NULL WHERE source GLOB 'account:*'";
    family.house.db.execute(older, []).unwrap();
    let read = family
        .house
        .call_from(From::InSpanish, asked, &family.bob, Value::Null)
        .await;
    assert!(
        spanish(&read).iter().any(|title| title == NEW_CODE),
        "a message from before keeps its words"
    );
    assert_eq!(family.kept(&family.adas), []);

    family.code(&family.ada).await;
    assert_eq!(
        family.notices(PHONE, &family.bob).await.len(),
        2,
        "a second code doesn't replace the first notice"
    );
}

#[tokio::test]
async fn whoever_uses_the_code_cannot_hide_the_notice_from_the_real_person() {
    let family = family().await;
    let code = family.code(&family.ada).await.body["code"].clone();
    let enroll = json!({ "username": "bob", "password": OTHER_PASSWORD, "invitation": code });
    let used = family
        .house
        .call_from(STRANGER, ("POST", "auth/enroll"), "", enroll)
        .await;
    assert_eq!(used.status, 200, "{}", used.body);
    let stranger = used.cookie;
    assert_eq!(
        family.house.call("GET", "me", &family.bob, Value::Null).await.status,
        401
    );

    family.seen(STRANGER, &stranger).await;
    assert_eq!(family.notices(STRANGER, &stranger).await[0]["unread"], false);
    let ways: Vec<(&str, &str)> = operations::paths()
        .iter()
        .filter(|item| item.path.starts_with("/api/v2/me/inbox"))
        .flat_map(|item| {
            item.operations
                .iter()
                .map(|operation| (operation.method.key(), item.path))
        })
        .collect();
    assert_eq!(
        ways,
        [("get", "/api/v2/me/inbox"), ("post", "/api/v2/me/inbox/seen")],
        "nothing removes an item"
    );
    for n in 0..150 {
        family
            .house
            .db
            .execute(
                "INSERT INTO reader_inbox_item(id,principal_id,kind,title,body,source,created_at)
                 VALUES(?1,?2,'security','New sign-in to your account','',?1,?3)",
                params![format!("sign-in:{n}"), family.bobs, now() + 60 + n],
            )
            .unwrap();
    }

    let login = json!({ "username": "bob", "password": OTHER_PASSWORD });
    let back = family
        .house
        .call_from(TABLET, ("POST", "auth/wordperch"), "", login)
        .await;
    assert_eq!(back.status, 200, "{}", back.body);
    let told = family.notices(TABLET, &back.cookie).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        (&told[0]["title"], &told[0]["unread"]),
        (&json!(NEW_CODE), &json!(true))
    );
    assert_eq!(family.house.inbox(TABLET, &back.cookie).await.len(), 60);
}

#[tokio::test]
async fn a_notice_is_new_on_each_device_until_that_device_has_seen_it() {
    let family = family().await;
    let tablet = family.house.sign_in("bob", TABLET, "").await;
    family.code(&family.ada).await;
    family.seen(PHONE, &family.bob).await;
    assert_eq!(family.notices(PHONE, &family.bob).await[0]["unread"], false);
    assert_eq!(family.notices(TABLET, &tablet).await[0]["unread"], true);
    family.seen(TABLET, &tablet).await;
    assert_eq!(family.notices(TABLET, &tablet).await[0]["unread"], false);

    family
        .house
        .db
        .execute(
            "UPDATE reader_inbox_item SET created_at=created_at-31*86400 WHERE source GLOB 'account:*'",
            [],
        )
        .unwrap();
    let later = family.house.sign_in("bob", STRANGER, "").await;
    assert_eq!(family.notices(STRANGER, &later).await[0]["unread"], false);
}

#[tokio::test]
async fn a_changed_role_tells_the_person_and_an_unchanged_one_does_not() {
    let family = family().await;
    for (role, title, words) in [
        ("admin", "You\u{2019}re an admin now", "Ada made you an admin."),
        (
            "reader",
            "You\u{2019}re no longer an admin",
            "Ada changed your role from Admin to Reader.",
        ),
    ] {
        let told = family.kept(&family.bobs).len();
        for _ in 0..2 {
            assert_eq!(family.make(&family.ada, &family.bobs, role).await.status, 200);
        }
        let kept = family.kept(&family.bobs);
        assert_eq!(kept.len(), told + 1, "{role}");
        let (shown, body) = kept.last().unwrap();
        assert_eq!(shown, title);
        assert!(body.starts_with(words), "{body}");
    }
    let last = family.make(&family.ada, &family.adas, "reader").await;
    assert_eq!(last.body["code"], "last_admin");
    assert_eq!(family.kept(&family.adas), [], "a refused change isn't announced");

    family.make(&family.ada, &family.bobs, "admin").await;
    assert_eq!(family.make(&family.ada, &family.adas, "reader").await.status, 200);
    let own = family.kept(&family.adas);
    assert!(own[0].1.starts_with("You changed your role from Admin to Reader."));
}

#[tokio::test]
async fn unlinking_the_other_sign_in_tells_the_person_once() {
    let family = family().await;
    let path = format!("admin/readers/{}/sign-in/oidc", family.bobs);
    let unlink = || family.house.call("DELETE", &path, &family.ada, Value::Null);
    assert!(unlink().await.status < 500);
    assert_eq!(family.kept(&family.bobs), [], "nothing was linked");
    family
        .house
        .db
        .execute(
            "INSERT INTO reader_oidc_identity(issuer,subject,principal_id,linked_at) VALUES('https://id.example.test','b',?,1)",
            [&family.bobs],
        )
        .unwrap();
    unlink().await;
    unlink().await;
    let kept = family.kept(&family.bobs);
    assert_eq!(kept.len(), 1);
    assert!(
        kept[0]
            .1
            .starts_with("Ada unlinked your account from the other sign-in service"),
        "{}",
        kept[0].1
    );
}

#[tokio::test]
async fn the_server_code_is_named_instead_of_a_person() {
    let family = family().await;
    let by_code = "Someone with the code from the server computer";
    for cookies in [
        family.house.owner.clone(),
        format!("{}; {}", family.bob, family.house.owner),
    ] {
        assert_eq!(family.code(&cookies).await.status, 200);
        let (_, body) = family.kept(&family.bobs).pop().unwrap();
        assert!(
            body.starts_with(&format!("{by_code} made a new sign-in code")),
            "{body}"
        );
    }
    let made = family.make(&family.house.owner, &family.bobs, "admin").await;
    assert_eq!(made.status, 200, "{}", made.body);
    let (_, body) = family.kept(&family.bobs).pop().unwrap();
    assert!(body.starts_with(&format!("{by_code} made you an admin.")), "{body}");

    let told = family.kept(&family.bobs).len();
    let code = "c".repeat(43);
    family
        .house
        .db
        .execute(
            "INSERT INTO bootstrap_challenge VALUES(1,?,?,0,1)",
            params![verifier(&code).as_slice(), now() + 900],
        )
        .unwrap();
    let claim = |code: String| json!({ "code": code, "name": "Owner" });
    let wrong = family
        .house
        .call("POST", "setup/claim", "", claim("d".repeat(43)))
        .await;
    assert_eq!(wrong.status, 401);
    assert_eq!(family.kept(&family.bobs).len(), told, "a wrong code changes nothing");
    let entered = family.house.call("POST", "setup/claim", "", claim(code)).await;
    assert_eq!(entered.status, 201, "{}", entered.body);
    for admin in [&family.adas, &family.bobs] {
        let (title, body) = family.kept(admin).pop().unwrap();
        assert_eq!(title, "You\u{2019}re no longer an admin");
        assert!(body.starts_with(by_code), "{body}");
    }
}

#[tokio::test]
async fn a_refused_request_and_a_new_persons_code_tell_nobody() {
    let family = family().await;
    let before = family.house.count("SELECT count(*) FROM reader_inbox_item");
    let closed = family.ada.split(';').next().unwrap();
    for cookies in [family.bob.as_str(), closed, ""] {
        assert!(family.code(cookies).await.status >= 400);
        assert!(family.make(cookies, &family.bobs, "admin").await.status >= 400);
    }
    let admins = family.house.call(
        "POST",
        "admin/account-invitations",
        &family.house.owner,
        json!({ "readerId": family.adas }),
    );
    assert!(admins.await.status >= 400, "an admin's sign-in isn't reset with a code");
    let new = family.house.call(
        "POST",
        "admin/account-invitations",
        &family.ada,
        json!({ "username": "carol" }),
    );
    assert_eq!(new.await.status, 200);
    assert_eq!(family.house.count("SELECT count(*) FROM reader_inbox_item"), before);
}

#[tokio::test]
async fn every_signed_in_device_is_told_except_the_one_that_did_it() {
    let family = family().await;
    let tablet = family.house.sign_in("bob", TABLET, "").await;
    let session = |cookie: &str| verifier(cookie.split('=').nth(1).unwrap());
    for (device, cookie) in [("phone", &family.bob), ("tablet", &tablet)] {
        family
            .house
            .db
            .execute(
                "INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,created_at,updated_at)
                 VALUES(?1,?2,?3,?2,'relay','https://push.test/'||?2,0,1,1)",
                params![family.bobs, device, session(cookie).as_slice()],
            )
            .unwrap();
    }
    let tx = family.house.db.unchecked_transaction().unwrap();
    let change = Change::Role(Role::Reader);
    let reached = |except| {
        let told = post::<Tested>(&tx, &family.bobs, By::You, &change, except, now()).unwrap();
        let mut names: Vec<String> = told.devices.into_iter().map(|device| device.id).collect();
        names.sort();
        names
    };
    assert_eq!(reached(None), ["phone", "tablet"]);
    assert_eq!(reached(Some(session(&family.bob))), ["tablet"]);
    let ended = every_admin_ended::<Tested>(&tx, std::slice::from_ref(&family.bobs), now()).unwrap();
    assert_eq!(ended[0].devices.len(), 2);
}

#[tokio::test]
async fn signing_out_someones_device_tells_the_person_on_the_ones_left() {
    let family = family().await;
    let tablet = family.house.sign_in("bob", TABLET, "").await;
    let path = format!("admin/readers/{}/devices", family.bobs);
    let id = async |name: &str| {
        let listed = family.house.call("GET", &path, &family.ada, Value::Null).await;
        let devices = listed.body["devices"].as_array().unwrap().clone();
        let found = devices.into_iter().find(|device| device["name"] == name);
        found.unwrap()["id"].as_str().unwrap().to_owned()
    };
    let phone = format!("{path}/{}", id("Bob\u{2019}s phone").await);
    let closed = family.ada.split(';').next().unwrap();
    for cookies in [family.bob.as_str(), closed, ""] {
        assert!(family.house.call("DELETE", &phone, cookies, Value::Null).await.status >= 400);
    }
    assert_eq!(family.kept(&family.bobs), [], "a refused request tells nobody");

    let ended = family.house.call("DELETE", &phone, &family.ada, Value::Null).await;
    assert_eq!(ended.status, 204, "{}", ended.body);
    assert_eq!(
        family.house.call("GET", "me", &family.bob, Value::Null).await.status,
        401
    );
    let told = family.notices(TABLET, &tablet).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["title"], "One of your devices was signed out");
    let body = told[0]["body"].as_str().unwrap();
    assert!(body.starts_with("Ada signed you out on Bob\u{2019}s phone."), "{body}");
    assert!(told[0]["deviceId"].is_null());

    let again = family.house.call("DELETE", &phone, &family.ada, Value::Null).await;
    assert_eq!(again.status, 404);
    assert_eq!(family.kept(&family.bobs).len(), 1, "it was already signed out");

    let last = format!("{path}/{}", id("Bob\u{2019}s tablet").await);
    let by_code = family
        .house
        .call("DELETE", &last, &family.house.owner, Value::Null)
        .await;
    assert_eq!(by_code.status, 204, "{}", by_code.body);
    let back = family.house.sign_in("bob", PHONE, "").await;
    let told = family.notices(PHONE, &back).await;
    assert_eq!(told.len(), 2, "it waits for the next sign-in");
    assert!(told.iter().any(|item| {
        item["body"]
            .as_str()
            .unwrap()
            .starts_with("Someone with the code from the server computer signed you out on Bob\u{2019}s tablet.")
    }));
    assert_eq!(family.kept(&family.adas), []);
}
