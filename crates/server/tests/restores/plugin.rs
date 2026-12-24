use super::elsewhere::Bucket;
use super::*;

pub(super) const BUILT: &str = env!("CARGO_BIN_EXE_wordperch");
const S3: &str = "s3-storage";

pub(super) fn shelf() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf")
}

pub(super) fn shelf_of(program: &Path) -> PathBuf {
    let beside = program
        .ancestors()
        .nth(2)
        .map(|folder| folder.join("share/wordperch/shelf"));
    beside.filter(|folder| folder.is_dir()).unwrap_or_else(shelf)
}

impl Server {
    pub(super) fn plugin(&self, id: &str) -> Value {
        let list = self.as_owner("GET", "admin/marketplace").body;
        let mut items = list["items"].as_array().unwrap().iter();
        items.find(|item| item["id"] == id).unwrap().clone()
    }

    pub(super) fn adds_storage(&self) {
        self.adds(S3);
    }

    pub(super) fn adds(&self, id: &str) {
        let item = self.plugin(id);
        let asked = json!({"version": item["version"], "permissions": item["permissions"]});
        let path = format!("admin/marketplace/{id}/get");
        let added = self.ask("POST", &path, Some(&self.owner), Some(&asked));
        assert_eq!((added.status, &added.body["state"]), (202, &json!("INSTALLED")));
    }

    fn removes_storage(&self) {
        let removed = self.as_owner("DELETE", &format!("admin/marketplace/{S3}?signIns=keep"));
        assert!((200..300).contains(&removed.status), "{}", removed.body);
    }

    fn switches_storage(&self, verb: &str) {
        let switched = self.as_owner("POST", &format!("admin/plugins/{S3}/{verb}"));
        assert_eq!(switched.status, 200, "{}", switched.body);
    }

    fn missing(&self) -> Value {
        self.as_owner("GET", "admin/backups").body["storagePlugin"]["state"].clone()
    }

    pub(super) fn says_copying_stopped(&self) -> Value {
        self.as_owner("GET", "admin/backups").body["storageLost"].clone()
    }

    fn saved_storage(&self) -> Vec<String> {
        self.list(
            "SELECT address || bucket || region || key_id || hex(secret) || set_id || hex(set_key) FROM backup_storage",
        )
    }

    fn forgets_it_was_ever_a_plugin(&self) {
        fs::remove_file(self.state().join("plugins").join(format!("{S3}.wasm"))).unwrap();
        self.sql(&format!("DELETE FROM plugin_installation WHERE id='{S3}'"));
        self.sql("DELETE FROM server_setting WHERE name LIKE 'plugins.%'");
    }

    pub(super) fn copies_one_more(&self) {
        let before = self.storage()["last"]["number"].as_i64().unwrap();
        self.copy_now();
        assert_eq!(self.until_copied(before + 1)["problem"], Value::Null);
    }
}

#[test]
fn nothing_is_copied_while_the_plugin_is_away_and_everything_works_once_it_is_back() {
    let bucket = Bucket::new();
    let server = Server::claimed();
    server.removes_storage();
    let details = bucket.details();
    assert_eq!(server.missing(), "GET");
    assert_eq!(server.refuses("PUT", "", &details), "storage_plugin_needed");
    let search = json!({"storage": details, "recoveryKey": "4HKQ-9TWC-7NYD-PX3G-RM6E-VJ4A-C9FT-7QKX"});
    assert_ne!(server.told("POST", "/find", &search).status, 200);
    assert_eq!((bucket.s3.seen(), server.storage()), (Vec::new(), Value::Null));

    server.adds_storage();
    assert_eq!(server.missing(), Value::Null);
    let key = server.copies_to(&details);
    server.until_copied(1);
    let saved = server.saved_storage();
    let kept = bucket.s3.names();
    for (away, state, back) in [("off", "OFF", "on"), ("removed", "GET", "added")] {
        if away == "off" {
            server.switches_storage("disable");
        } else {
            server.removes_storage();
        }
        assert_eq!(server.missing(), state);
        let before = server.newest("nightly");
        server.copy_now();
        server.until("the backup is made", || server.newest("nightly") != before);
        pause();
        let storage = server.storage();
        assert_eq!((&storage["problem"], &storage["sending"]), (&Value::Null, &Value::Null));
        assert_eq!(server.saved_storage(), saved, "the address and the keys are kept");
        assert!(kept.iter().all(|name| bucket.s3.names().contains(name)), "{away}");
        if back == "on" {
            server.switches_storage("enable");
        } else {
            server.adds_storage();
        }
        server.copies_one_more();
        let copies = server.found(&details, &key);
        assert!(copies.as_array().unwrap().iter().all(|copy| copy["complete"] == true));
    }
}

#[test]
fn a_server_that_copied_before_storage_was_a_plugin_keeps_copying() {
    let bucket = Bucket::new();
    let mut server = Server::claimed();
    let key = server.copies_to(&bucket.details());
    server.until_copied(1);
    let saved = server.saved_storage();
    server.stop();
    server.forgets_it_was_ever_a_plugin();

    server.start();
    assert_eq!(
        (server.plugin(S3)["state"].as_str(), server.missing()),
        (Some("INSTALLED"), Value::Null)
    );
    assert_eq!(server.saved_storage(), saved);
    server.copies_one_more();
    assert_eq!(server.found(&bucket.details(), &key).as_array().unwrap().len(), 2);

    server.removes_storage();
    server.stop();
    server.start();
    assert_eq!(server.missing(), "GET", "a removed plugin stays removed");
    assert_eq!(server.saved_storage(), saved);
}

#[test]
fn a_server_that_never_copied_is_only_offered_the_plugin() {
    let mut server = Server::empty();
    server.stop();
    server.forgets_it_was_ever_a_plugin();
    server.start();
    assert_eq!(server.plugin(S3)["state"], "GET");
    server.stop();
    server.start();
    assert_eq!(server.missing(), "GET");
}

#[test]
fn a_restore_says_copying_stopped_only_where_it_did() {
    let bucket = Bucket::new();
    let server = Server::claimed();
    server.copies_to(&bucket.details());
    server.until_copied(1);
    let saved = server.saved_storage();
    assert_eq!(server.restore(&server.newest("nightly"))["state"], "done");
    assert_eq!(
        (server.says_copying_stopped(), server.saved_storage()),
        (Value::Null, saved)
    );

    let without = Server::claimed();
    without.removes_storage();
    let backup = without.back_up();
    assert_eq!(without.restore(&backup)["state"], "done");
    assert_eq!(without.says_copying_stopped(), Value::Null, "this server never copied");
}
