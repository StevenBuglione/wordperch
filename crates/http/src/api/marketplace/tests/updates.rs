use std::collections::BTreeSet;

use wordperch_intelligence_api::tasks::store::now_ms;

use super::*;
use crate::api::marketplace::idle;

const NEXT: &[u8] = b"the next synthetic program";
const PROGRAM_PATH: &str = "admin/plugin-updates/program/claude";

async fn installed() -> World {
    let world = World::new(passing()).await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    world
}

impl World {
    async fn publish(&self, version: &str, sha256: &str) {
        self.vendor.registry.set_file(DOWNLOAD, NEXT);
        self.vendor.publish(version, sha256);
        self.vendor.follow(&self.host.recipes).await;
    }

    async fn updates(&self) -> Value {
        self.ok("GET", "admin/plugin-updates", Value::Null).await
    }

    async fn once_updated(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..600 {
            let updates = self.updates().await;
            if wanted(&updates) {
                return updates;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{}", self.updates().await);
    }
}

fn none_available(updates: &Value) -> bool {
    updates["available"].as_array().unwrap().is_empty()
}

fn update(version: &str) -> Value {
    json!({"version": version, "permissions": []})
}

#[tokio::test]
async fn an_ai_program_waits_for_the_owner_then_updates_and_can_go_back_for_good() {
    let world = installed().await;
    world.publish("9.1.0", &sha256(NEXT)).await;
    let waiting = world.updates().await;
    assert_eq!(
        waiting["automatic"], false,
        "nothing updates itself until it is turned on"
    );
    let offered = &waiting["available"][0];
    assert_eq!(
        (&offered["kind"], &offered["from"], &offered["to"]),
        (&json!("PROGRAM"), &json!("9.0.0"), &json!("9.1.0"))
    );
    let (status, answer) = world
        .send("POST", &format!("{PROGRAM_PATH}/update"), update("9.0.9"))
        .await;
    assert_eq!((status, &answer["code"]), (409, &json!("item_changed")));

    world
        .ok("POST", &format!("{PROGRAM_PATH}/update"), update("9.1.0"))
        .await;
    let updated = world
        .once_updated(|updates| none_available(updates) && updates["recent"][0].is_object())
        .await;
    let change = &updated["recent"][0];
    assert_eq!(
        (&change["how"], &change["to"], &change["canGoBack"]),
        (&json!("OWNER"), &json!("9.1.0"), &json!(true)),
        "{updated}"
    );

    let back = world.ok("POST", &format!("{PROGRAM_PATH}/back"), Value::Null).await;
    assert_eq!(back["recent"][0]["how"], "WENT_BACK");
    assert_eq!(back["recent"][0]["to"], "9.0.0");
    let left = &back["available"][0];
    assert_eq!(
        (&left["to"], &left["rejected"], &left["automatic"]),
        (&json!("9.1.0"), &json!(true), &json!(false))
    );
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([]), "the version left behind isn't brought back");
}

#[tokio::test]
async fn a_program_that_fails_to_update_leaves_the_old_one_working() {
    let world = installed().await;
    world.publish("9.1.0", &sha256(b"another file")).await;
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!(["claude"]));
    let failed = world
        .once_updated(|updates| updates["available"][0]["progress"]["problem"].is_string())
        .await;
    assert!(failed["recent"].as_array().unwrap().is_empty());
    let item = world.item(CLAUDE).await;
    assert_eq!(
        (state(&item), &item["program"]["installed"]),
        ("INSTALLED", &json!("9.0.0"))
    );
}

#[tokio::test]
async fn new_terms_wait_for_the_owner_while_the_program_keeps_working() {
    let world = installed().await;
    world.host.recipes.withdraw("claude").unwrap();
    world.publish("9.1.0", &sha256(NEXT)).await;
    let offered = world.updates().await["available"][0].clone();
    assert_eq!(offered["asks"].as_array().unwrap().len(), 1, "{offered}");
    assert_eq!(offered["automatic"], false);
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([]));
    let path = format!("{PROGRAM_PATH}/update");
    let (status, answer) = world.send("POST", &path, update("9.1.0")).await;
    assert_eq!((status, &answer["code"]), (409, &json!("update_needs_approval")));

    let later = world
        .ok("POST", &format!("{PROGRAM_PATH}/later"), json!({"version": "9.1.0"}))
        .await;
    assert_eq!(later["available"][0]["later"], true);
    assert_eq!(world.item(CLAUDE).await["program"]["installed"], "9.0.0");
    let mut allowed = update("9.1.0");
    allowed["terms"] = offered["terms"].clone();
    allowed["allow"] = json!(true);
    world.ok("POST", &path, allowed).await;
    world.once_updated(none_available).await;
    assert_eq!(world.item(CLAUDE).await["program"]["installed"], "9.1.0");
}

#[tokio::test]
async fn overnight_updates_need_the_switch_and_a_quiet_server() {
    let world = installed().await;
    world.publish("9.1.0", &sha256(NEXT)).await;
    let mut failed = BTreeSet::new();
    let at = now_ms();
    assert!(!idle::round(&world.server, at, &mut failed).await, "the switch is off");
    let on = world
        .ok("PUT", "admin/plugin-updates", json!({"automatic": true}))
        .await;
    assert_eq!(on["automatic"], true);

    let task = "INSERT INTO ai_task(id,kind,status,origin,title,started_at,finished_at)
                VALUES('t','chat','done','reader','T',?1,?1)";
    world.home.db.execute(task, [at - 60_000]).unwrap();
    assert!(
        !idle::round(&world.server, at, &mut failed).await,
        "somebody just chatted"
    );
    let later = at + 60 * 60 * 1000;
    assert!(idle::round(&world.server, later, &mut failed).await);
    assert_eq!(
        world.item(CLAUDE).await["program"]["installed"],
        "9.0.0",
        "a recipe WordPerch hasn't reviewed never updates itself"
    );
    assert!(failed.is_empty());
}

#[test]
fn the_night_is_the_servers_own() {
    let offset = i64::from(wordperch_core::java::system_offset(1_700_000_000));
    let midnight = 1_700_006_400 - offset;
    let hour = |hour: i64| idle::night(midnight + hour * 3600);
    let nights: Vec<i64> = (0..24).filter(|&at| hour(at)).collect();
    assert_eq!(nights, [1, 2, 3, 4, 5]);
}
