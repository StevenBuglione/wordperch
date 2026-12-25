#![cfg(test)]

use workspace_hack as _;

mod desk;

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use desk::{Desk, public};
use serde_json::Value;
use wordperch_manager::Reach;
use wordperch_manager_api::Service;
use wordperch_signals::event::{Failed, Panicked};
use wordperch_signals::{hub, record};
use wordperch_store::DATABASE_FILE;
use wordperch_telemetry::Kept;
use wordperch_telemetry_api::{Gauges, Records as _};

#[derive(Debug, PartialEq)]
enum End {
    Mended,
    Handed(Option<String>),
}

fn text<'a>(finding: &'a Value, path: &str) -> &'a str {
    finding.pointer(path).and_then(Value::as_str).unwrap_or_default()
}

fn is_about_this_computer(found: &Value) -> bool {
    let is_its_own_disk = text(found, "/check") == "disk" && !text(found, "/link").is_empty();
    is_its_own_disk || text(found, "/check") == "sandbox"
}

fn open_problems(desk: &Desk) -> Vec<Value> {
    let printed = desk.prints(&["doctor"]);
    let findings = printed.get("findings").and_then(Value::as_array).unwrap().clone();
    findings
        .into_iter()
        .filter(|found| ["broken", "notice"].contains(&text(found, "/condition")))
        .filter(|found| !is_about_this_computer(found))
        .collect()
}

fn remove_named_line(message: &str) {
    let mut words = message.split(' ');
    let line: usize = words.nth(1).unwrap().parse().unwrap();
    let file = words.nth(1).unwrap();
    let held = fs::read_to_string(file).unwrap();
    let kept: Vec<&str> = held
        .lines()
        .enumerate()
        .filter(|(at, _)| at + 1 != line)
        .map(|(_, line)| line)
        .collect();
    fs::write(file, kept.join("\n")).unwrap();
}

fn follow(desk: &Desk) -> Vec<(String, End)> {
    let mut tried = BTreeSet::new();
    let mut handed: Vec<(String, End)> = Vec::new();
    for _ in 0..12 {
        let left = open_problems(desk);
        let codes: BTreeSet<String> = left
            .iter()
            .map(|found| text(found, "/problem/code").to_owned())
            .collect();
        let next = left
            .iter()
            .find(|found| !handed.iter().any(|(code, _)| code == text(found, "/problem/code")));
        let Some(next) = next else {
            let mended = tried.into_iter().filter(|code| !codes.contains(code));
            handed.extend(mended.map(|code| (code, End::Mended)));
            return handed;
        };
        let code = text(next, "/problem/code").to_owned();
        assert!(!text(next, "/problem/cause").is_empty(), "{next}");
        let fix = text(next, "/problem/fix");
        if fix.starts_with("wordperch ") && tried.insert(code.clone()) {
            if code == "setting_refused" {
                remove_named_line(text(next, "/problem/message"));
            }
            let words: Vec<&str> = fix.split(' ').skip(1).collect();
            desk.prints(&words);
        } else {
            assert_eq!(
                next.pointer("/problem/needsPerson"),
                Some(&Value::Bool(true)),
                "nobody can act on {next}"
            );
            let link = next.get("link").and_then(Value::as_str).map(str::to_owned);
            handed.push((code, End::Handed(link)));
        }
    }
    panic!("the output leads in circles: {handed:?}, {:?}", open_problems(desk));
}

fn planted(plant: impl FnOnce(&Desk)) -> (Desk, Vec<(String, End)>) {
    let desk = Desk::installed();
    plant(&desk);
    let ends = follow(&desk);
    (desk, ends)
}

fn is_mended(code: &str, plant: impl FnOnce(&Desk)) -> Desk {
    let (desk, ends) = planted(plant);
    assert_eq!(ends, [(code.to_owned(), End::Mended)]);
    assert_eq!(desk.service(), Service::Running);
    assert_eq!(desk.notes(), 1, "nothing a reader wrote is lost");
    desk
}

fn is_handed_over(code: &str, page: Option<&str>, plant: impl FnOnce(&Desk)) {
    let (_desk, ends) = planted(plant);
    let link = page.map(|page| public(&format!("/reader/#/admin/{page}")));
    assert_eq!(ends, [(code.to_owned(), End::Handed(link))]);
}

#[test]
fn a_healthy_server_needs_nothing() {
    let (_desk, ends) = planted(|_| ());
    assert!(ends.is_empty(), "{ends:?}");
}

#[test]
fn a_stopped_server() {
    is_mended("server_stopped", Desk::stop);
}

#[test]
fn a_deleted_service() {
    is_mended("service_missing", |desk| {
        fs::remove_file(desk.path("units/wordperch.service")).unwrap();
    });
}

#[test]
fn a_disabled_service() {
    is_mended("service_missing", Desk::turn_off);
}

#[test]
fn a_lost_key_with_a_backup() {
    is_mended("key_lost", |desk| {
        desk.update();
        fs::remove_file(desk.key()).unwrap();
        desk.stop();
    });
}

#[test]
fn a_lost_key_without_a_backup() {
    is_handed_over("key_lost", None, |desk| fs::remove_file(desk.key()).unwrap());
}

#[test]
fn another_servers_key() {
    is_handed_over("key_wrong", None, |desk| {
        let other = Desk::installed();
        fs::copy(other.key(), desk.key()).unwrap();
    });
}

#[test]
fn a_key_others_can_read() {
    let desk = is_mended("key_refused", |desk| {
        fs::set_permissions(desk.key(), fs::Permissions::from_mode(0o644)).unwrap();
    });
    assert_eq!(fs::metadata(desk.key()).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_damaged_database() {
    let desk = Desk::installed();
    desk.stop();
    let file = desk.state().join(DATABASE_FILE);
    fs::write(file, "not a database ".repeat(600)).unwrap();
    let ends = follow(&desk);
    assert!(
        ends.contains(&("database_damaged".to_owned(), End::Handed(None))),
        "{ends:?}"
    );
}

#[test]
fn a_taken_port() {
    let desk = is_mended("port_in_use", |desk| {
        desk.stop();
        desk.take_port(8785);
    });
    let record = fs::read(desk.path("wordperch/installation.json")).unwrap();
    let record: Value = serde_json::from_slice(&record).unwrap();
    assert_eq!(record.get("port").and_then(Value::as_u64), Some(8786));
}

#[test]
fn a_broken_settings_line() {
    let desk = is_mended("setting_refused", |desk| {
        desk.stop();
        desk.add_setting("PASSWORD=hunter2");
    });
    assert!(
        !fs::read_to_string(desk.path("wordperch/settings.env"))
            .unwrap()
            .contains("hunter2")
    );
}

#[test]
fn an_interrupted_update() {
    let desk = is_mended("change_unfinished", Desk::update_without_power);
    let status = desk.prints(&["status"]);
    assert_eq!(status.pointer("/release/build").and_then(Value::as_u64), Some(2));
}

#[test]
fn a_failed_backup() {
    let desk = is_mended("backup_failed", |desk| {
        desk.sql(
            "INSERT INTO server_job(id,kind,subject,title,state,position,failure,created_at,finished_at)
             VALUES('b','backup','nightly','Back up the server','failed',1,'backup_no_space',
               unixepoch()-60,unixepoch()-60)",
        );
    });
    assert_eq!(fs::read_dir(desk.state().join("backups")).unwrap().count(), 1);
}

#[test]
fn a_silent_library() {
    is_handed_over("library_silent", Some("libraries"), |desk| {
        desk.sql("UPDATE library_connection SET base_url='http://127.0.0.1:9'");
    });
}

#[test]
fn a_plugin_that_waits_for_approval() {
    is_handed_over("approval_waiting", Some("plugins"), |desk| {
        desk.sql("INSERT INTO server_alert(kind,subject,name,since) VALUES('approval_waiting','maps','Maps',1)");
    });
}

#[test]
fn a_plugin_that_fails() {
    is_handed_over("plugin_failed", Some("plugins"), |desk| {
        desk.sql("INSERT INTO server_alert(kind,subject,name,since) VALUES('plugin_failed','maps','Maps',1)");
    });
}

#[test]
fn a_server_without_an_owner() {
    is_handed_over("owner_missing", None, |desk| {
        desk.sql("UPDATE installation SET owner=NULL");
    });
}

#[test]
fn an_address_without_https() {
    is_handed_over("address_not_secure", None, Desk::forget_settings);
}

#[test]
fn a_full_disk() {
    is_handed_over("disk_full", None, Desk::fill_disk);
}

#[test]
fn an_expired_certificate() {
    is_handed_over("certificate_refused", None, |desk| {
        desk.reaches(Reach::Certificate("has a certificate that is out of date"));
    });
}

#[test]
fn the_links_open_pages_the_app_has() {
    let places = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/flutter/lib/domain/owner_place.dart"
    );
    let places = fs::read_to_string(places).unwrap();
    for page in ["backups", "libraries", "plugins"] {
        assert!(places.contains(&format!("{page}('{page}')")), "{page}");
    }
}

#[test]
fn doctor_and_logs_hold_no_secrets_or_reading_content() {
    let desk = Desk::installed();
    let secrets = [
        "hunter2",
        "lighthouse",
        "Ada Lovelace",
        "tok-5up3r",
        "kavita-pass",
        "ada-id",
    ];
    desk.sql(
        "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
           VALUES('n2','ada-id','lighthouse','lighthouse','c1.xhtml',0,5,'the lighthouse','about the lighthouse',1,1);
         INSERT INTO ai_thread(id,principal_id,title,mode,book_title,created_at,updated_at,last_line)
           VALUES('t','ada-id','The lighthouse','chat','Lighthouse',1,1,'lighthouse');
         UPDATE library_connection SET base_url='http://ada:kavita-pass@127.0.0.1:9/tok-5up3r';
         INSERT INTO server_job(id,kind,subject,title,state,position,failure,created_at,finished_at)
           VALUES('b','backup','nightly','Back up the lighthouse','failed',1,'hunter2',1,unixepoch())",
    );
    desk.add_setting("WORDPERCH_OIDC_CLIENT_SECRET=hunter2");
    desk.add_setting("WORDPERCH_BASE_PATH=hunter2");
    hub::develop([("ada-id".to_owned(), i64::MAX)]);
    let development = hub::development("ada-id").unwrap();
    let kept = Kept::open(&desk.state(), "0.1.0").unwrap();
    wordperch_signals::send(Panicked {
        file: "crates/library/src/lib.rs",
        line: 7,
    });
    wordperch_signals::send(Failed::of(
        &development,
        "ai",
        "the lighthouse chapter, hunter2, tok-5up3r",
    ));
    kept.collect(record::now(), Gauges::default()).unwrap();
    drop(kept);
    let key = fs::read(desk.key()).unwrap();

    let mut printed = vec![desk.prints(&["doctor"])];
    let logs = desk.prints(&["logs"]);
    let entries = logs.get("entries").and_then(Value::as_array).unwrap();
    assert!(!entries.is_empty(), "the server recorded what happened");
    for entry in entries {
        let number = entry.get("number").and_then(Value::as_i64).unwrap().to_string();
        printed.push(desk.prints(&["logs", &number]));
    }
    desk.forget_settings();
    printed.extend([logs, desk.prints(&["doctor"]), desk.prints(&["doctor", "--fix"])]);
    assert!(
        printed
            .iter()
            .any(|said| said.to_string().contains("WORDPERCH_BASE_PATH"))
    );
    for said in printed {
        let said = said.to_string();
        for secret in secrets {
            assert!(
                !said.to_lowercase().contains(&secret.to_lowercase()),
                "{secret} in {said}"
            );
        }
        assert!(!said.contains(str::from_utf8(&key).unwrap_or("no text").trim()));
    }
}
