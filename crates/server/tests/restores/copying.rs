use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use wordperch_testkit::s3::{KEY_ID, SECRET, Trouble};

use super::elsewhere::Bucket;
use super::*;

impl Server {
    pub(super) fn copy_now(&self) {
        let begun = self.told("POST", "/copy", &json!({}));
        assert_eq!(begun.status, 202, "{}", begun.body);
    }

    pub(super) fn by_hand(&self) -> usize {
        let found = self.as_owner("GET", "admin/backups").body;
        let backups = found["backups"].as_array().unwrap().iter();
        backups.filter(|backup| backup["origin"] == "manual").count()
    }

    pub(super) fn until_failed(&self) -> String {
        self.until("copying fails", || !self.storage()["problem"].is_null());
        let problem = self.storage()["problem"].clone();
        assert_ne!(problem["advice"].as_str().unwrap(), "");
        problem["reason"].as_str().unwrap().to_owned()
    }

    fn alerts(&self) -> Vec<String> {
        let found = self.as_owner("GET", "admin/alerts").body;
        let alerts = found["alerts"].as_array().unwrap().iter();
        alerts.map(|alert| alert["kind"].as_str().unwrap().to_owned()).collect()
    }

    pub(super) fn found(&self, storage: &Value, key: &str) -> Value {
        let search = json!({"storage": storage, "recoveryKey": key});
        let found = self.told("POST", "/find", &search);
        assert_eq!(found.status, 200, "{}", found.body);
        found.body["copies"].clone()
    }

    fn brings_back(&self, storage: &Value, key: &str, copy: &Value) -> Value {
        let chosen = json!({"storage": storage, "recoveryKey": key, "copy": copy["copy"]});
        let begun = self.told("POST", "/restore", &chosen);
        assert_eq!(begun.status, 202, "{}", begun.body);
        self.fetched()
    }
}

fn with(details: &Value, name: &str, value: Value) -> Value {
    let mut changed = details.clone();
    changed[name] = value;
    changed
}

#[test]
fn nothing_is_saved_or_copied_before_the_storage_works_and_the_key_is_kept() {
    let bucket = Bucket::new();
    let server = Server::claimed();
    let details = bucket.details();
    for (wrong, code) in [
        (with(&details, "secret", json!("another")), "storage_key_refused"),
        (with(&details, "bucket", json!("another")), "storage_failed"),
        (
            with(&details, "address", json!("ftp://example.com")),
            "storage_address_refused",
        ),
        (with(&details, "bucket", json!(" ")), "backup_storage_incomplete"),
        (with(&details, "secret", Value::Null), "storage_key_needed"),
    ] {
        let mut wrong = wrong;
        if wrong["secret"].is_null() {
            wrong.as_object_mut().unwrap().remove("secret");
        }
        assert_eq!(server.refuses("PUT", "", &wrong), code, "{wrong}");
    }
    assert_eq!(server.storage(), Value::Null);
    assert_eq!(
        server.refuses("POST", "/confirm", &json!({"end": "AAAA"})),
        "recovery_key_not_shown"
    );
    assert_eq!(server.refuses("POST", "/copy", &json!({})), "backup_storage_not_set_up");
    assert_eq!(
        server.refuses("POST", "/recovery-key", &json!({})),
        "backup_storage_not_set_up"
    );

    let saved = server.told("PUT", "", &details);
    assert_eq!(saved.status, 200, "{}", saved.body);
    let key = saved.body["recoveryKey"].as_str().unwrap().to_owned();
    let storage = server.storage();
    assert_eq!((&storage["on"], &storage["unconfirmed"]), (&json!(false), &json!(true)));
    assert_eq!(
        server.refuses("POST", "/confirm", &json!({"end": "0000"})),
        "recovery_key_end_wrong"
    );
    server.back_up();
    assert_eq!(
        bucket.s3.names(),
        Vec::<String>::new(),
        "nothing goes there before the key is kept"
    );
    server.confirms(&key);
    let storage = server.until_copied(1);
    assert_eq!(
        (&storage["unconfirmed"], &storage["problem"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(
        server.refuses("POST", "/confirm", &json!({"end": "0000"})),
        "recovery_key_not_shown"
    );

    let mut again = with(&details, "region", details["region"].clone());
    again.as_object_mut().unwrap().remove("secret");
    let kept = server.told("PUT", "", &again);
    assert_eq!((kept.status, &kept.body["recoveryKey"]), (200, &Value::Null));
    assert_eq!(
        server.refuses("PUT", "", &with(&again, "keyId", json!("ANOTHER"))),
        "storage_key_needed"
    );
    server.keeps_quiet(&key);
    server.until_copied(2);

    let left = server.told("DELETE", "", &json!({}));
    assert_eq!((left.status, &left.body["storage"]), (200, &Value::Null));
    assert_eq!(
        server.found(&bucket.details(), &key).as_array().unwrap().len(),
        2,
        "the copies stay"
    );
}

impl Server {
    fn keeps_quiet(&self, key: &str) {
        let listing = self.as_owner("GET", "admin/backups").body.to_string();
        let backup = self.backups().join(self.back_up()).join(DATABASE_FILE);
        let copied = String::from_utf8_lossy(&fs::read(backup).unwrap()).into_owned();
        let live = String::from_utf8_lossy(&fs::read(self.state().join(DATABASE_FILE)).unwrap()).into_owned();
        for secret in [SECRET, key, &key.replace('-', "")] {
            for (place, text) in [
                ("reply", &listing),
                ("log", &self.log()),
                ("backup", &copied),
                ("database", &live),
            ] {
                assert!(!text.contains(secret), "a secret is in the {place}");
            }
        }
        for (place, text) in [("log", &self.log()), ("backup", &copied)] {
            assert!(!text.contains(KEY_ID), "the key's ID is in the {place}");
        }
    }
}

#[test]
fn only_the_signed_in_owner_reaches_the_storage() {
    let bucket = Bucket::new();
    let server = Server::claimed();
    let made = server.ask(
        "POST",
        "admin/keys",
        Some(&server.owner),
        Some(&json!({"label": "Script", "scopes": ["admin"]})),
    );
    let key = format!("authorization: Bearer {}\r\n", made.body["secret"].as_str().unwrap());
    let details = bucket.details();
    for (method, path) in [
        ("PUT", ""),
        ("DELETE", ""),
        ("POST", "/recovery-key"),
        ("POST", "/confirm"),
        ("POST", "/copy"),
        ("POST", "/find"),
        ("POST", "/restore"),
    ] {
        let path = format!("admin/backup-storage{path}");
        let elsewhere = "origin: https://elsewhere.example\r\n";
        let elsewhere = server.send(method, &path, elsewhere, Some(&server.owner), Some(&details));
        assert_eq!(elsewhere.unwrap().status, 403, "{method} {path} from another site");
        let nobody = server.ask(method, &path, None, Some(&details));
        assert!([401, 403].contains(&nobody.status), "{method} {path} signed out");
        let script = server.send(method, &path, &key, None, Some(&details)).unwrap();
        assert!([401, 403].contains(&script.status), "{method} {path} with a key");
    }
    assert_eq!(bucket.s3.seen(), []);
}

#[test]
fn a_storage_that_fails_is_told_and_never_holds_up_the_backup() {
    let bucket = Bucket::new();
    let server = Server::claimed();
    let key = server.copies_to(&bucket.details());
    server.until_copied(1);
    let failing = "copy_failed".to_owned();
    for (trouble, reason) in [
        (Trouble::KeyRefused, "storage_key_refused"),
        (Trouble::Full, "storage_full"),
    ] {
        bucket.s3.suffers(move |_| Some(trouble));
        let before = server.by_hand();
        server.copy_now();
        server.until("the backup is made", || server.by_hand() != before);
        assert_eq!(server.until_failed(), reason);
        server.until("the owner is told", || server.alerts().contains(&failing));
        assert_eq!(
            server.storage()["last"]["number"],
            1,
            "the last good copy is still told"
        );
        bucket.s3.recovers();
        server.copy_now();
        server.until("copying works again", || {
            let storage = server.storage();
            storage["problem"].is_null() && storage["last"]["number"] != 1
        });
        server.until("the owner is told no more", || !server.alerts().contains(&failing));
        server.sql("UPDATE backup_storage SET sent_number=1");
    }
    let hiccups = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&hiccups);
    let sent = server.storage()["last"]["sentAt"].clone();
    let before = server.by_hand();
    bucket
        .s3
        .suffers(move |_| (counted.fetch_add(1, Ordering::Relaxed) < 2).then_some(Trouble::Broken));
    server.copy_now();
    server.until("the copy gets through", || {
        server.by_hand() != before && server.storage()["last"]["sentAt"] != sent
    });
    assert!(hiccups.load(Ordering::Relaxed) > 2);
    assert_eq!(
        server.storage()["problem"],
        Value::Null,
        "a short outage is nothing to tell"
    );
    let found = server.found(&bucket.details(), &key);
    assert!(found.as_array().unwrap().iter().all(|copy| copy["complete"] == true));
}

#[test]
fn a_restart_while_sending_leaves_only_good_copies() {
    let bucket = Bucket::new();
    let mut server = Server::claimed();
    let key = server.copies_to(&bucket.details());
    server.until_copied(1);
    let stuck = |seen: &wordperch_testkit::s3::Seen| {
        (seen.writes() && seen.name.ends_with("/database")).then_some(Trouble::Silent)
    };
    bucket.s3.suffers(stuck);
    server.copy_now();
    server.until("the second copy is being sent", || {
        !server.storage()["sending"].is_null()
    });
    server.stop();
    let records = |names: Vec<String>| names.iter().filter(|name| name.ends_with("/complete")).count();
    assert_eq!(records(bucket.s3.names()), 1, "the one cut off is no copy");
    bucket.s3.recovers();
    server.sql("UPDATE backup_storage SET tried_at=tried_at-300");
    server.start();
    server.until_copied(3);
    let found = server.found(&bucket.details(), &key);
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|copy| copy["complete"] == true));
}

#[test]
fn a_copy_that_cannot_be_trusted_changes_nothing() {
    let bucket = Bucket::new();
    let mut old = Server::claimed();
    let key = old.copies_to(&bucket.details());
    old.until_copied(1);
    old.stop();
    let new = Server::empty();
    let first = if key.starts_with('A') { "C" } else { "A" };
    for (typed, code) in [
        (key.get(1..).unwrap().to_owned(), "recovery_key_length"),
        (format!("0{}", key.get(1..).unwrap()), "recovery_key_letter"),
        (format!("{first}{}", key.get(1..).unwrap()), "recovery_key_mistyped"),
    ] {
        let mut asked = json!({"storage": bucket.details(), "recoveryKey": typed});
        assert_eq!(new.refuses("POST", "/find", &asked), code);
        asked["copy"] = json!("x");
        assert_eq!(new.refuses("POST", "/restore", &asked), code);
    }
    let other = new.told("PUT", "", &bucket.details()).body["recoveryKey"].clone();
    let nothing = json!({"storage": bucket.details(), "recoveryKey": other});
    assert_eq!(new.refuses("POST", "/find", &nothing), "no_copies");

    let copy = new.found(&bucket.details(), &key)[0].clone();
    fs::set_permissions(&new.root, fs::Permissions::from_mode(0o555)).unwrap();
    let ended = new.brings_back(&bucket.details(), &key, &copy);
    fs::set_permissions(&new.root, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(ended["reason"], "restore_key_not_added");

    let names = bucket.s3.names();
    let database = names.iter().find(|name| name.ends_with("/database")).unwrap();
    let mut bytes = bucket.s3.bytes(database);
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    bucket.s3.keep(database, &bytes);
    let ended = new.brings_back(&bucket.details(), &key, &copy);
    assert_eq!(ended["reason"], "copy_damaged");
    assert_ne!(ended["advice"].as_str().unwrap(), "");
    let seen = new.as_owner("GET", "admin/backups").body;
    assert_eq!((&seen["backups"], &seen["restore"]), (&json!([]), &Value::Null));
    assert_eq!(
        fs::read_dir(new.backups()).unwrap().count(),
        0,
        "nothing is left behind"
    );
}
