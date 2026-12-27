mod brought;
mod by_command;
mod joined;
mod music;
mod without_a_program;

use std::collections::BTreeSet;

use wordperch_agents::recipes::programs::provider_of;
use wordperch_agents::sandbox::{Role, Run};
use wordperch_testkit::engine::Transcript;

use super::*;
use crate::api::marketplace::idle;

const NEXT: &[u8] = b"the next synthetic program";
const PROGRAM_PATH: &str = "admin/plugin-updates/program/claude";
const HOUR: i64 = 60 * 60 * 1000;
const DETAILS: &str = "openlibrary";

fn night(day: i64) -> i64 {
    let offset = i64::from(wordperch_core::java::system_offset(1_900_000_000));
    let midnight = 1_900_022_400 - offset;
    midnight * 1000 + day * 24 * HOUR + 2 * HOUR
}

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
        self.vendor.follow("claude", &self.host.recipes).await;
    }

    async fn turn_on(&self) {
        let on = json!({"automatic": true});
        let updates = self.ok("PUT", "admin/plugin-updates", on).await;
        assert_eq!(updates["automatic"], true);
    }

    async fn sleep_through(&self, at: i64) -> bool {
        idle::look(&self.server, at, &mut BTreeSet::new()).await
    }

    async fn installed(&self) -> Value {
        self.item(CLAUDE).await["program"]["installed"].clone()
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
    assert_eq!(failed["recent"], json!([]));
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
    let at = night(1);
    assert!(!idle::look(&world.server, at, &mut failed).await, "the switch is off");
    world.turn_on().await;

    let task = "INSERT INTO ai_task(id,kind,status,origin,title,started_at,finished_at)
                VALUES('t','chat','done','reader','T',?1,?1)";
    world.home.db.execute(task, [at - 60_000]).unwrap();
    assert!(
        !idle::look(&world.server, at, &mut failed).await,
        "somebody just chatted"
    );
    let later = at + 60 * 60 * 1000;
    assert!(idle::look(&world.server, later, &mut failed).await);
    assert_eq!(
        world.item(CLAUDE).await["program"]["installed"],
        "9.0.0",
        "a recipe WordPerch hasn't reviewed never updates itself"
    );
    assert!(failed.is_empty());
}

async fn reviewed() -> World {
    let world = World::reviewed().await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    world.turn_on().await;
    world.publish("9.1.0", &sha256(NEXT)).await;
    assert_eq!(world.updates().await["available"][0]["automatic"], true);
    world
}

#[tokio::test]
async fn an_idle_server_updates_a_reviewed_program_at_night_by_itself() {
    let world = reviewed().await;
    assert!(!world.sleep_through(night(0) + 10 * HOUR).await, "not at noon");
    assert_eq!(world.installed().await, "9.0.0");

    assert!(world.sleep_through(night(1)).await);
    assert_eq!(world.installed().await, "9.1.0");
    let updates = world.updates().await;
    assert!(none_available(&updates), "{updates}");
    let change = &updates["recent"][0];
    assert_eq!(
        (&change["how"], &change["from"], &change["to"], &change["canGoBack"]),
        (&json!("AUTOMATIC"), &json!("9.0.0"), &json!("9.1.0"), &json!(true)),
        "{updates}"
    );
    assert!(world.sleep_through(night(2)).await);
    assert_eq!(
        world.updates().await["recent"].as_array().unwrap().len(),
        1,
        "the next night has nothing to do"
    );
}

#[tokio::test]
async fn an_update_waits_for_a_reader_an_answer_and_a_program_in_use() {
    let world = reviewed().await;
    let (db, at) = (&world.home.db, night(1));
    db.pragma_update(None, "foreign_keys", false).unwrap();
    let reading =
        "INSERT INTO reading_evidence_writer(principal_id,edition_id,href,epoch,server_epoch,session_verifier,
                     checkpoint_revision,next_offset,last_end,last_recorded_ms,expires_ms)
                   VALUES('ada','e','one.xhtml','epoch','server',x'00',1,0,0,?1,?1)";
    db.execute(reading, [at - HOUR / 2]).unwrap();
    assert!(!world.sleep_through(at).await, "somebody is reading");

    let answering =
        "INSERT INTO ai_task(id,kind,status,origin,title,started_at) VALUES('t','chat','running','reader','T',?1)";
    db.execute(answering, [at - 5 * HOUR]).unwrap();
    assert!(!world.sleep_through(at + HOUR).await, "a long answer is still running");
    db.execute("UPDATE ai_task SET status='done',finished_at=started_at", [])
        .unwrap();
    assert_eq!(world.installed().await, "9.0.0");

    let image = format!("sha256:{}", "a1".repeat(32));
    world.engine.script(&image, Transcript::new(0).held());
    let runtime = world.host.runtime.as_ref().unwrap();
    let mut run = Run::new(Role::Agent, &image, &["talk"], provider_of("claude"));
    run.volume = Some(runtime.volume_name(provider_of("claude"), "ada").unwrap());
    let talking = runtime.start(&run).await.unwrap();
    let mut failed = BTreeSet::new();
    assert!(idle::look(&world.server, at + HOUR, &mut failed).await);
    assert_eq!(world.installed().await, "9.0.0", "the program is in use");
    assert!(failed.is_empty(), "waiting isn't failing");
    talking.destroy().await;

    assert!(idle::look(&world.server, at + 2 * HOUR, &mut failed).await);
    assert_eq!(world.installed().await, "9.1.0", "the same night, once it is free");
}

#[tokio::test]
async fn a_program_that_went_back_is_left_alone_until_there_is_a_newer_one() {
    let world = reviewed().await;
    assert!(world.sleep_through(night(1)).await);
    world.ok("POST", &format!("{PROGRAM_PATH}/back"), Value::Null).await;
    assert_eq!(world.installed().await, "9.0.0");
    for day in 2..5 {
        assert!(world.sleep_through(night(day)).await);
        assert_eq!(world.installed().await, "9.0.0", "night {day}");
    }
    let recent = world.updates().await["recent"].clone();
    assert_eq!(recent.as_array().unwrap().len(), 2, "{recent}");

    let newest = b"a program newer than the one left behind";
    world.vendor.registry.set_file(DOWNLOAD, newest);
    world.vendor.publish("9.2.0", &sha256(newest));
    world.vendor.follow("claude", &world.host.recipes).await;
    assert!(world.sleep_through(night(5)).await);
    assert_eq!(world.installed().await, "9.2.0");
}

fn from_an_older_release(home: &Home, id: &str, version: &str, manifest: &str) {
    let file = format!("{id}.wasm");
    let bytes = std::fs::read(shelf().join(&file)).unwrap();
    let mut manifest: Value = serde_json::from_str(manifest).unwrap();
    manifest["version"] = json!(version);
    let older = wordperch_plugins::package::with_manifest(&bytes, &manifest.to_string());
    let folder = home.state.path().join("plugins");
    std::fs::create_dir_all(&folder).unwrap();
    let placed = std::fs::File::create(folder.join(file)).unwrap();
    std::io::Write::write_all(&mut &placed, &older).unwrap();
    placed.set_modified(std::time::UNIX_EPOCH).unwrap();
    home.db
        .execute(
            "INSERT INTO plugin_installation(id,enabled,granted_json,settings_json,updated_at,reviewed_sha256)
             VALUES(?1,1,?2,json_object('providerDigest',?3),1,?3)",
            rusqlite::params![id, manifest["permissions"].to_string(), sha256(&older)],
        )
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reviewed_plugin_updates_itself_at_night_and_going_back_lasts() {
    let home = Home::new();
    let manifest = include_str!("../../../../../../plugins/contract-fixtures/openlibrary.json");
    from_an_older_release(&home, DETAILS, "1.9.0", manifest);
    let world = World::at(home, passing()).await;
    let installed = async || world.item(DETAILS).await["installed"].clone();
    assert_eq!(installed().await, "1.9.0");
    world.turn_on().await;
    assert!(world.sleep_through(night(1)).await);
    assert_eq!(installed().await, "2.1.0");
    let change = world.updates().await["recent"][0].clone();
    assert_eq!((&change["id"], &change["how"]), (&json!(DETAILS), &json!("AUTOMATIC")));

    let back = format!("admin/plugin-updates/plugin/{DETAILS}/back");
    world.ok("POST", &back, Value::Null).await;
    assert!(world.sleep_through(night(2)).await);
    assert_eq!(installed().await, "1.9.0", "the owner's choice stays");
}

#[test]
fn the_night_is_the_servers_own() {
    let offset = i64::from(wordperch_core::java::system_offset(1_700_000_000));
    let midnight = 1_700_006_400 - offset;
    let hour = |hour: i64| idle::night(midnight + hour * 3600);
    let nights: Vec<i64> = (0..24).filter(|&at| hour(at)).collect();
    assert_eq!(nights, [1, 2, 3, 4, 5]);
}
