use serde_json::{Value, json};

use crate::api::signed_in::tests::{From, House, Reply};

const PHONE: From<'static> = From::App("phone", "Ada%E2%80%99s%20iPhone");

async fn asks(house: &House) -> Value {
    let reply = house
        .call("POST", "agent-requests", "", json!({ "name": " Agent on study " }))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.body
}

async fn fetches(house: &House, offer: &Value) -> Reply {
    let path = format!("agent-requests/{}/exchange", offer["id"].as_str().unwrap());
    house.call("POST", &path, "", json!({ "proof": offer["proof"] })).await
}

async fn answers(house: &House, cookie: &str, offer: &Value, action: &str, days: Option<i32>) -> Reply {
    let path = format!("admin/agent-requests/{}/{action}", offer["id"].as_str().unwrap());
    let mut body = json!({ "code": offer["code"] });
    if let Some(days) = days {
        body["expiresInDays"] = days.into();
    }
    house.call("POST", &path, cookie, body).await
}

fn told(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["code"].as_str())
}

#[tokio::test]
async fn an_agent_an_admin_approved_manages_the_server_until_it_is_removed() {
    let house = House::new();
    let offer = asks(&house).await;
    assert_eq!(
        told(&fetches(&house, &offer).await),
        (409, Some("agent_request_pending"))
    );
    let seen = house
        .call(
            "POST",
            "admin/agent-requests/review",
            &house.owner,
            json!({ "code": offer["code"] }),
        )
        .await;
    assert_eq!((seen.status, &seen.body["name"]), (200, &json!("Agent on study")));
    assert_eq!(
        answers(&house, &house.owner, &offer, "approve", Some(30)).await.status,
        204
    );

    let given = fetches(&house, &offer).await;
    assert_eq!(given.status, 200, "{}", given.body);
    let key = &given.body["key"];
    assert_eq!(
        (&key["label"], &key["scopes"]),
        (&json!("Agent on study"), &json!(["admin"]))
    );
    let lasts = key["expiresAt"].as_i64().unwrap() - key["createdAt"].as_i64().unwrap();
    assert_eq!(lasts, 30 * 86_400);
    assert_eq!(told(&fetches(&house, &offer).await).0, 404, "a key is given once");

    let bearer = format!("Bearer {}", given.body["secret"].as_str().unwrap());
    assert_eq!(house.with_key(&bearer, "GET", "admin/overview", "").await, 200);
    for (method, path) in [
        ("GET", "notebook"),
        ("GET", "me/ai/threads"),
        ("GET", "books"),
        ("GET", "admin/keys"),
        ("POST", "admin/keys"),
        ("POST", "admin/agent-requests/review"),
        ("PUT", "admin/readers/someone/role"),
    ] {
        let status = house.with_key(&bearer, method, path, "").await;
        assert!([401, 403].contains(&status), "{method} {path}: {status}");
    }

    let listed = house.call("GET", "admin/keys", &house.owner, Value::Null).await;
    assert_eq!(listed.body["keys"][0]["label"], "Agent on study");
    let removed = format!("admin/keys/{}", key["id"].as_str().unwrap());
    assert_eq!(
        house.call("DELETE", &removed, &house.owner, Value::Null).await.status,
        204
    );
    assert_eq!(house.with_key(&bearer, "GET", "admin/overview", "").await, 401);
}

#[tokio::test]
async fn only_an_admin_with_administration_open_decides() {
    let house = House::new();
    let reader = house.enroll("bob", PHONE).await;
    let offer = asks(&house).await;
    for cookie in ["", reader.as_str()] {
        for (action, days) in [("approve", Some(30)), ("refuse", None)] {
            let status = answers(&house, cookie, &offer, action, days).await.status;
            assert!([401, 403].contains(&status), "{action}: {status}");
        }
    }
    let script = house.owner_key().await;
    assert_eq!(
        house.with_key(&script, "POST", "admin/agent-requests/review", "").await,
        403
    );
    assert_eq!(told(&fetches(&house, &offer).await).0, 409, "nothing was decided");
    assert_eq!(house.count("SELECT count(*) FROM api_key"), 1);
}

#[tokio::test]
async fn a_refused_agent_and_a_wrong_proof_get_nothing() {
    let house = House::new();
    let offer = asks(&house).await;
    let stranger = json!({ "id": offer["id"], "proof": "x".repeat(43) });
    assert_eq!(
        told(&fetches(&house, &stranger).await),
        (404, Some("agent_request_invalid"))
    );
    assert_eq!(answers(&house, &house.owner, &offer, "refuse", None).await.status, 204);
    let late = answers(&house, &house.owner, &offer, "approve", Some(30)).await;
    assert_eq!(told(&late), (404, Some("agent_request_invalid")));
    assert_eq!(
        told(&fetches(&house, &offer).await),
        (403, Some("agent_request_refused"))
    );
    assert_eq!(house.count("SELECT count(*) FROM api_key"), 0);
}

#[tokio::test]
async fn access_always_ends_and_names_are_plain() {
    let house = House::new();
    let offer = asks(&house).await;
    for days in [0, -1, 91] {
        let reply = answers(&house, &house.owner, &offer, "approve", Some(days)).await;
        assert_eq!(told(&reply), (422, Some("invalid_agent_request")), "{days}");
    }
    assert_eq!(answers(&house, &house.owner, &offer, "approve", None).await.status, 400);
    for name in ["", "  ", "a\nb", &"x".repeat(61)] {
        let reply = house.call("POST", "agent-requests", "", json!({ "name": name })).await;
        assert_eq!(told(&reply), (422, Some("invalid_agent_request")), "{name:?}");
    }
    let foreign = house.elsewhere("POST", "agent-requests", "").await;
    assert_eq!(foreign.status, 403);
}
