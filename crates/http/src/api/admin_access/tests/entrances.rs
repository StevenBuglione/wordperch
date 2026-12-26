use std::sync::Arc;

use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::after_code::{both, kavita};
use super::{Linked, linked};
use crate::api::signed_in::tests::{From, House, PASSWORD};

const BROWSER: From<'static> = From::Browser("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0");
const ADMINISTERS: [&str; 4] = ["admin/readers", "admin/libraries", "admin/backups", "admin/setup"];

async fn opens(house: &House, cookies: &str) -> Vec<u16> {
    let mut said = Vec::new();
    for path in ADMINISTERS {
        said.push(
            house
                .call_from(BROWSER, ("GET", path), cookies, Value::Null)
                .await
                .status,
        );
    }
    said
}

fn trusted_browser(home: &Linked, cookie: &str) {
    let token = cookie.strip_prefix("wordperch-reader=").unwrap();
    home.house
        .db
        .execute(
            "INSERT INTO admin_trusted_device(verifier,trusted_at) VALUES(?,1)",
            [verifier(token).as_slice()],
        )
        .unwrap();
}

#[tokio::test]
async fn an_empty_server_is_set_up_in_a_browser_before_anyone_can_sign_in() {
    let house = House::new();
    house
        .db
        .execute_batch("DELETE FROM admin_session; UPDATE installation SET owner=NULL;")
        .unwrap();
    let code = "c".repeat(43);
    house
        .db
        .execute(
            "INSERT INTO bootstrap_challenge VALUES(1,?,?,0,0)",
            params![verifier(&code).as_slice(), now() + 900],
        )
        .unwrap();
    assert_eq!(opens(&house, "").await, [403; 4]);
    let claim = json!({ "code": code, "name": "Ada" });
    let claimed = house.call_from(BROWSER, ("POST", "setup/claim"), "", claim).await;
    assert_eq!(claimed.status, 201, "{}", claimed.body);
    assert_eq!(opens(&house, &claimed.cookie).await, [200; 4]);
    let invited = house
        .call_from(
            BROWSER,
            ("POST", "admin/account-invitations"),
            &claimed.cookie,
            json!({ "username": "ada" }),
        )
        .await;
    assert_eq!(invited.status, 200, "{}", invited.body);
    let books = house
        .call_from(BROWSER, ("GET", "books"), &claimed.cookie, Value::Null)
        .await;
    assert_eq!((books.status, &books.body["code"]), (401, &json!("sign_in_required")));
}

async fn status(house: &House) -> Value {
    house
        .call_from(BROWSER, ("GET", "setup/status"), "", Value::Null)
        .await
        .body
}

#[tokio::test]
async fn a_signed_out_page_learns_the_command_that_makes_a_code_on_this_server() {
    let mut house = House::new();
    assert_eq!(
        status(&house).await["codeCommand"],
        Value::Null,
        "nothing says how it was installed"
    );
    Arc::get_mut(&mut house.server).unwrap().config.upkeep.program = Some("./start");
    let owned = status(&house).await;
    assert_eq!(
        owned,
        json!({ "state": "owner_exists", "codeCommand": "./start admin recover" })
    );
    house.db.execute("UPDATE installation SET owner=NULL", []).unwrap();
    let new = status(&house).await;
    assert_eq!(
        new,
        json!({ "state": "claim_required", "codeCommand": "./start admin claim" })
    );
}

#[tokio::test]
async fn the_server_computers_code_opens_administration_with_or_without_a_reader() {
    let home = kavita();
    let owner = home.redeem("", "c", false).await;
    assert_eq!(opens(&home.house, &owner).await, [200; 4]);
    assert_eq!(opens(&home.house, &both(&home.phone, &owner)).await, [200; 4]);
    let ended = format!("UPDATE admin_session SET expiry={}", now());
    home.house.db.execute_batch(&ended).unwrap();
    assert_eq!(opens(&home.house, &owner).await, [403; 4]);
}

#[tokio::test]
async fn an_admin_who_signs_in_to_a_browser_opens_administration_there() {
    let home = linked().await;
    let browser = home.house.sign_in("ada", BROWSER, "").await;
    assert_eq!(opens(&home.house, &browser).await, [403; 4]);
    trusted_browser(&home, &browser);
    let (status, owner, body) = home.open(&browser, json!({ "password": PASSWORD })).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(opens(&home.house, &both(&browser, &owner)).await, [200; 4]);
    assert_eq!(opens(&home.house, &both(&home.phone, &owner)).await, [403; 4]);
}

#[tokio::test]
async fn administration_that_was_open_during_the_upgrade_stays_open_or_is_confirmed_again() {
    let home = linked().await;
    let (_, owner, _) = home.open(&home.phone, home.secret()).await;
    assert_eq!(opens(&home.house, &both(&home.phone, &owner)).await, [200; 4]);
    let refused = home.house.call("GET", "admin/readers", &owner, Value::Null).await;
    assert_eq!(
        (refused.status, &refused.body["code"]),
        (403, &json!("owner_required")),
        "a page that kept only the administration cookie is asked to confirm"
    );
    let (status, again, _) = home.open(&home.phone, json!({ "password": PASSWORD })).await;
    assert_eq!(status, 200);
    assert_eq!(opens(&home.house, &both(&home.phone, &again)).await, [200; 4]);
}
