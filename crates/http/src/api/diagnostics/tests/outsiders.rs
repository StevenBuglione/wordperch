use serde_json::Value;
use wordperch_accounts_api::keys::Keys as _;

use super::PHONE;
use crate::api::signed_in::tests::House;
use crate::{Services, Tested};

fn routes() -> Vec<(String, String)> {
    let items = wordperch_contract::operations::paths().into_iter();
    let ours = items.filter(|item| item.path.contains("diagnostics"));
    let routes: Vec<_> = ours
        .flat_map(|item| item.operations.iter().map(|one| (one, item.path)))
        .map(|(one, path)| {
            (
                one.method.key().to_ascii_uppercase(),
                path.trim_start_matches("/api/v2/").replace("{problem}", "1"),
            )
        })
        .collect();
    assert!(routes.len() >= 11, "{routes:?}");
    routes
}

#[tokio::test]
async fn no_api_key_reaches_any_diagnostics_route() {
    let house = House::new();
    house.library();
    let ada = house.enroll("ada", PHONE).await;
    let key = house.owner_key().await;
    for (method, path) in routes() {
        let whole = format!("/api/v2/{path}");
        assert_eq!(<Tested as Services>::AccountsKeys::scope_for(&method, &whole), None);
        for cookie in ["", &ada, &house.owner] {
            let status = house.with_key(&key, &method, &path, cookie).await;
            assert!(
                matches!(status, 401 | 403),
                "{method} {path} answered {status} to a key"
            );
        }
    }
    assert_eq!(house.mine(&ada).await["everydayRecords"], 0);
}

#[tokio::test]
async fn a_request_without_a_sign_in_which_is_all_a_plugin_can_send_reaches_nothing() {
    let house = House::new();
    house.library();
    for (method, path) in routes() {
        let status = house.call(&method, &path, "", Value::Null).await.status;
        assert!(matches!(status, 401 | 403), "{method} {path} answered {status}");
    }
}
