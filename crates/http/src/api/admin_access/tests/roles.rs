use serde_json::{Value, json};

use super::after_code::both;
use super::{Linked, linked};
use crate::api::signed_in::tests::{From, Reply};

struct Family {
    home: Linked,
    ada: String,
    bob: String,
    adas: String,
    bobs: String,
}

async fn family() -> Family {
    let home = linked().await;
    let bob = home.house.enroll("bob", From::App("phone", "Bob")).await;
    let (_, owner, _) = home.open(&home.phone, home.secret()).await;
    let ada = both(&home.phone, &owner);
    let mut family = Family {
        home,
        ada,
        bob,
        adas: String::new(),
        bobs: String::new(),
    };
    family.adas = family.id("ada").await;
    family.bobs = family.id("bob").await;
    family
}

impl Family {
    async fn people(&self) -> Vec<Value> {
        let shown = self
            .home
            .house
            .call("GET", "admin/readers", &self.ada, Value::Null)
            .await;
        assert_eq!(shown.status, 200, "{}", shown.body);
        shown.body["readers"].as_array().unwrap().clone()
    }

    async fn id(&self, name: &str) -> String {
        let people = self.people().await;
        let person = people.iter().find(|person| person["name"] == name).unwrap();
        person["id"].as_str().unwrap().to_owned()
    }

    async fn role(&self, id: &str) -> Value {
        let people = self.people().await;
        people.iter().find(|person| person["id"] == id).unwrap()["role"].clone()
    }

    async fn make(&self, cookies: &str, id: &str, role: &str) -> Reply {
        let path = format!("admin/readers/{id}/role");
        self.home
            .house
            .call("PUT", &path, cookies, json!({ "role": role }))
            .await
    }
}

#[tokio::test]
async fn an_admin_gives_and_takes_the_role_and_the_next_request_knows() {
    let family = family().await;
    assert_eq!(family.role(&family.adas).await, "admin");
    assert_eq!(family.role(&family.bobs).await, "reader");
    let may_link = |body: &Value| body["linked"].clone();
    let before = family
        .home
        .house
        .call("GET", "me/admin", &family.bob, Value::Null)
        .await;
    assert_eq!(may_link(&before.body), json!(false));

    let given = family.make(&family.ada, &family.bobs, "admin").await;
    assert_eq!(given.status, 200, "{}", given.body);
    assert_eq!(family.role(&family.bobs).await, "admin");
    let after = family
        .home
        .house
        .call("GET", "me/admin", &family.bob, Value::Null)
        .await;
    assert_eq!(may_link(&after.body), json!(true));

    let taken = family.make(&family.ada, &family.bobs, "reader").await;
    assert_eq!(taken.status, 200, "{}", taken.body);
    let last = family
        .home
        .house
        .call("GET", "me/admin", &family.bob, Value::Null)
        .await;
    assert_eq!(may_link(&last.body), json!(false));
    assert_eq!(
        family
            .home
            .house
            .call("GET", "admin/readers", &family.ada, Value::Null)
            .await
            .status,
        200,
        "the other admin keeps what was open"
    );
}

#[tokio::test]
async fn an_admin_made_a_reader_loses_open_administration_at_once() {
    let family = family().await;
    assert_eq!(family.make(&family.ada, &family.bobs, "admin").await.status, 200);
    let stepped_down = family.make(&family.ada, &family.adas, "reader").await;
    assert_eq!(stepped_down.status, 200, "{}", stepped_down.body);
    for path in ["admin/readers", "admin/backups", "admin/plugins"] {
        let reply = family.home.house.call("GET", path, &family.ada, Value::Null).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (403, &json!("owner_required")),
            "{path}"
        );
    }
    let reading = family
        .home
        .house
        .call("GET", "me/devices", &family.ada, Value::Null)
        .await;
    assert_eq!(reading.status, 200, "they are still a reader");
}

#[tokio::test]
async fn the_last_admin_keeps_the_role_and_the_account() {
    let family = family().await;
    family.home.house.library();
    let itself = family.make(&family.ada, &family.adas, "reader").await;
    assert_eq!((itself.status, &itself.body["code"]), (409, &json!("last_admin")));
    for path in ["admin/link", "me"] {
        let reply = family.home.house.call("DELETE", path, &family.ada, Value::Null).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (409, &json!("last_admin")),
            "{path}"
        );
    }
    assert_eq!(family.role(&family.adas).await, "admin");
}

#[tokio::test]
async fn nobody_else_changes_a_role() {
    let family = family().await;
    let (house, target) = (&family.home.house, format!("admin/readers/{}/role", family.bobs));
    for cookies in ["", &family.bob, &family.home.phone] {
        let reply = family.make(cookies, &family.bobs, "admin").await;
        assert_eq!((reply.status, &reply.body["code"]), (403, &json!("owner_required")));
    }
    let elsewhere = house.elsewhere("PUT", &target, &family.ada).await;
    assert_eq!(
        (elsewhere.status, &elsewhere.body["code"]),
        (403, &json!("untrusted_origin"))
    );
    let key = house.owner_key_from(&family.ada).await;
    assert_eq!(house.with_key(&key, "PUT", &target, "").await, 403);
    for role in ["owner", "Admin", ""] {
        let reply = family.make(&family.ada, &family.bobs, role).await;
        assert_eq!(
            (reply.status, &reply.body["code"]),
            (400, &json!("invalid_role")),
            "{role}"
        );
    }
    assert_eq!(family.make(&family.ada, "nobody", "admin").await.status, 404);
    assert_eq!(family.role(&family.bobs).await, "reader");
}
