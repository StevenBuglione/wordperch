use std::os::unix::fs::symlink;

use super::*;

const COME_BACK: &str = "These plugins come back when WordPerch starts: ";
const INSTALL: &str = "Install these under Plugins to use them again: ";
const KAVITA: &str = "wordperch-kavita";
const PASSWORD: &str = "The sun sets at the airport.";

struct Stopped {
    lived: Lived,
    kept: Vec<String>,
    books: Vec<String>,
}

struct Fresh {
    lived: Lived,
    kept: Vec<String>,
    books: Vec<String>,
    told: String,
}

fn released(root: &Path, left_out: &[&str]) -> PathBuf {
    let release = root.join("release");
    let shelf = release.join("share/wordperch/shelf");
    fs::create_dir_all(&shelf).unwrap();
    fs::create_dir(release.join("bin")).unwrap();
    let program = release.join("bin/wordperch");
    symlink(plugin::BUILT, &program).unwrap();
    if left_out != ["everything"] {
        stock(&program, left_out);
    }
    program
}

fn stock(program: &Path, left_out: &[&str]) {
    let shelf = plugin::shelf_of(program);
    for file in fs::read_dir(plugin::shelf()).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), shelf.join(file.file_name())).unwrap();
    }
    let catalog = shelf.join("shelf.json");
    let mut listed: Value = serde_json::from_slice(&fs::read(&catalog).unwrap()).unwrap();
    let items = listed["items"].as_array_mut().unwrap();
    items.retain(|item| !left_out.iter().any(|id| item["id"] == *id));
    fs::write(catalog, listed.to_string()).unwrap();
    for id in left_out {
        fs::remove_file(shelf.join(format!("{id}.wasm"))).unwrap();
    }
}

impl Server {
    fn forgets_they_were_ever_plugins(&self) {
        for id in PARTS {
            fs::remove_file(self.state().join("plugins").join(format!("{id}.wasm"))).unwrap();
        }
        self.sql("DELETE FROM plugin_installation; DELETE FROM plugin_change");
        self.sql("DELETE FROM server_setting WHERE name LIKE 'plugins.%'");
    }

    pub(crate) fn signs_in(&self, name: &str) -> String {
        let account = json!({"username": name, "password": PASSWORD});
        let reply = self.ask("POST", "auth/wordperch", None, Some(&account));
        assert_eq!(reply.status, 200, "{}", reply.body);
        let mut set = reply
            .head
            .lines()
            .filter_map(|line| line.split_once("wordperch-reader="));
        format!("wordperch-reader={}", set.next().unwrap().1.split(';').next().unwrap())
    }
}

impl Lived {
    fn at_home(server: Server) -> Self {
        for id in PARTS {
            server.adds(id);
        }
        Self::in_use(server).with_a_voice()
    }

    fn in_every_backup(&self) -> Vec<String> {
        let storage =
            "SELECT address || bucket || region || key_id || hex(secret) || set_id || hex(set_key) FROM backup_storage";
        let left_out = self.server.list(storage);
        let kept = self.kept().into_iter();
        kept.filter(|line| !left_out.contains(line)).collect()
    }

    fn stopped(mut self) -> Stopped {
        self.server.until("the books are listed", || self.books().len() > 2);
        let (kept, books) = (self.in_every_backup(), self.books());
        self.server.copies_one_more();
        self.server.stop();
        Stopped {
            lived: self,
            kept,
            books,
        }
    }

    fn reads_again(&self, book: &str) {
        assert_eq!(self.library()["plugin"], Value::Null);
        let opened = self.opens(book);
        assert_eq!(opened.status, 200, "the library answers: {}", opened.body);
        self.voice_answers();
    }
}

impl Stopped {
    fn moves_to(mut self, server: Server, told: String) -> Fresh {
        self.lived.server = server;
        self.lived.reader = self.lived.server.signs_in("ada");
        Fresh {
            lived: self.lived,
            kept: self.kept,
            books: self.books,
            told,
        }
    }

    fn by_command(self, program: PathBuf) -> Fresh {
        let old = &self.lived.server;
        let snapshot = old.root.join("snapshot");
        let snapshot = snapshot.to_str().unwrap();
        let made = old.command(&["backup", "create", snapshot]).status().unwrap();
        assert!(made.success());
        let mut told = String::new();
        let server = Server::begun(program, |server| {
            fs::copy(old.root.join("key"), server.root.join("key")).unwrap();
            let state = server.state();
            let mut restore = server.command(&["backup", "restore", snapshot, state.to_str().unwrap()]);
            let restored = restore.stderr(Stdio::piped()).output().unwrap();
            told = String::from_utf8(restored.stderr).unwrap();
            assert!(restored.status.success(), "{told}");
            let manifest: Value = serde_json::from_slice(&restored.stdout).unwrap();
            assert!(manifest["sha256"].is_string(), "{manifest}");
        });
        self.moves_to(server, told)
    }

    fn by_storage(self) -> Fresh {
        let mut server = Server::begun(plugin::BUILT.into(), |_| {});
        let (place, key) = (self.lived.bucket.details(), self.lived.recovery.clone());
        let search = json!({"storage": place, "recoveryKey": key});
        let needed = server.as_owner("GET", "admin/backups").body["storagePlugin"].clone();
        assert_eq!(
            (&needed["name"], &needed["state"]),
            (&json!("S3 storage"), &json!("GET")),
            "an empty server says what it needs and offers it"
        );
        assert_eq!(server.refuses("POST", "/find", &search), "storage_plugin_needed");
        server.adds_storage();
        let found = server.told("POST", "/find", &search);
        assert_eq!(found.status, 200, "{}", found.body);
        let newest = &found.body["copies"][0]["copy"];
        let chosen = json!({"storage": place, "recoveryKey": key, "copy": newest});
        let begun = server.told("POST", "/restore", &chosen);
        assert_eq!(begun.status, 202, "{}", begun.body);
        assert_eq!(server.fetched(), Value::Null);
        assert_eq!(server.restored()["state"], "done");
        assert!(server.same_process());
        let told = server.log();
        self.moves_to(server, told)
    }
}

impl Fresh {
    fn nothing_is_lost(&self) {
        assert_eq!(self.lived.in_every_backup(), self.kept);
        assert_eq!(
            self.lived.server.storage(),
            Value::Null,
            "no backup holds the storage keys"
        );
        assert_eq!(self.lived.server.says_copying_stopped(), true);
        assert!(
            self.told.contains("set copying up again under Backups"),
            "{}",
            self.told
        );
    }

    fn works(&self) {
        self.nothing_is_lost();
        self.lived
            .server
            .until("the plugins are back", || self.lived.library()["plugin"].is_null());
        assert_eq!(self.lived.books(), self.books);
        self.lived.reads_again(&self.books[0]);
    }

    fn copies_again(&self) {
        self.lived.server.copies_to(&self.lived.bucket.details());
        assert_eq!(self.lived.server.until_copied(1)["problem"], Value::Null);
        assert_eq!(self.lived.server.says_copying_stopped(), Value::Null);
    }

    fn is_missing(&self, id: &str, state: &str) {
        let item = self.lived.server.plugin(id);
        assert_eq!(
            (&item["missing"], &item["state"]),
            (&json!(true), &json!(state)),
            "{item}"
        );
        assert!(
            item["problem"]
                .as_str()
                .unwrap()
                .contains("Its settings are still here")
        );
    }

    fn told_to_install(&self, names: &str) {
        assert!(self.told.contains(&format!("{INSTALL}{names}.")), "{}", self.told);
    }
}

#[test]
fn a_backup_from_before_they_were_plugins_works_on_a_fresh_server() {
    let old = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {})).stopped();
    old.lived.server.forgets_they_were_ever_plugins();
    let fresh = old.by_command(plugin::BUILT.into());
    let named = format!("{COME_BACK}Kavita, Your own voice service.");
    assert!(fresh.told.contains(&named), "{}", fresh.told);
    fresh.works();
    assert_eq!(fresh.lived.server.plugin("s3-storage")["state"], "GET");
    fresh.lived.server.adds_storage();
    fresh.copies_again();
}

#[test]
fn a_backup_with_the_plugins_works_on_a_fresh_server() {
    let old = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {})).stopped();
    let fresh = old.by_command(plugin::BUILT.into());
    let named = format!("{COME_BACK}S3 storage, Kavita, Your own voice service.");
    assert!(fresh.told.contains(&named), "{}", fresh.told);
    fresh.works();
    fresh.copies_again();
}

impl Lived {
    fn asks(&self, method: &str, path: &str, body: &Value) -> Value {
        let reply = self.reads(method, path, body);
        assert_eq!(reply.status, 200, "{method} {path}: {}", reply.body);
        reply.body
    }

    fn title(&self, book: &str) -> Value {
        self.asks("GET", &format!("books/{book}/detail"), &Value::Null)["book"]["title"].clone()
    }

    fn syncs_again(&self) {
        self.server.sql(
            "UPDATE catalog_sync SET started_at=1,finished_at=1; UPDATE catalog_series SET changed_at='2020-01-01'",
        );
        self.server.until("the library is read again", || {
            self.books();
            self.server
                .list("SELECT CAST(count(*) AS TEXT) FROM catalog_sync WHERE finished_at IS NULL OR finished_at=1")
                == ["0"]
        });
    }
}

#[test]
fn what_was_changed_about_a_library_book_comes_back_and_can_still_be_taken_back() {
    const OURS: &str = "A title of our own";
    let lived = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {}));
    lived.server.until("the books are listed", || lived.books().len() > 2);
    let book = lived.books()[0].clone();
    let theirs = lived.title(&book);
    let details = format!("books/{book}/details");
    let changed = lived.asks("PUT", &format!("{details}/title"), &json!({ "value": OURS }));
    let cover = lived.asks("PUT", &format!("books/{book}/drawn-cover"), &Value::Null);
    assert_eq!(cover["drawn"], true, "{cover}");

    let fresh = lived.stopped().by_command(plugin::BUILT.into());
    fresh.works();
    let lived = &fresh.lived;
    assert_eq!(lived.asks("GET", &details, &Value::Null), changed);
    let shown = lived.asks("GET", &format!("books/{book}/detail"), &Value::Null);
    assert_eq!((&shown["book"]["title"], &shown["ownCover"]), (&json!(OURS), &cover));
    lived.syncs_again();
    assert_eq!(lived.title(&book), OURS, "it wins over the next sync");
    lived.asks("DELETE", &format!("{details}/title"), &Value::Null);
    assert_eq!(lived.title(&book), theirs);
}

#[test]
fn a_copy_in_storage_works_on_an_empty_server_that_first_adds_the_storage_plugin() {
    let old = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {})).stopped();
    let fresh = old.by_storage();
    fresh.works();
    fresh.copies_again();
}

#[test]
fn a_restore_without_kavitas_plugin_finishes_and_says_what_to_install() {
    let old = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {})).stopped();
    let release = tempfile::tempdir().unwrap();
    let mut fresh = old.by_command(released(release.path(), &[KAVITA]));
    fresh.told_to_install("Kavita");
    fresh.nothing_is_lost();
    fresh.is_missing(KAVITA, "UNAVAILABLE");
    assert_eq!(fresh.lived.library()["plugin"]["name"], "Kavita");
    fresh.lived.voice_answers();
    fresh.copies_again();

    fresh.lived.server.stop();
    fresh.lived.server.start();
    fresh.is_missing(KAVITA, "UNAVAILABLE");
    fresh.lived.server.stop();
    stock(&fresh.lived.server.program, &[]);
    fresh.lived.server.start();
    fresh.lived.reads_again(&fresh.books[0]);
    assert_eq!(fresh.lived.server.plugin(KAVITA)["missing"], Value::Null);
}

#[test]
fn a_restore_with_no_shelf_at_all_finishes_and_names_every_plugin() {
    let old = Lived::at_home(Server::begun(plugin::BUILT.into(), |_| {})).stopped();
    let release = tempfile::tempdir().unwrap();
    let mut fresh = old.by_command(released(release.path(), &["everything"]));
    fresh.told_to_install("S3 storage, Kavita, Your own voice service");
    fresh.nothing_is_lost();
    for id in PARTS {
        fresh.is_missing(id, "UNAVAILABLE");
    }
    let path = format!("admin/marketplace/{KAVITA}?signIns=keep");
    let gone = fresh.lived.server.as_owner("DELETE", &path);
    assert!((200..300).contains(&gone.status), "{}", gone.body);

    fresh.lived.server.stop();
    stock(&fresh.lived.server.program, &[]);
    fresh.lived.server.start();
    let states = PARTS.map(|id| fresh.lived.server.plugin(id)["state"].clone());
    assert_eq!(states, ["INSTALLED", "GET", "INSTALLED"], "a removed one stays removed");
    fresh.nothing_is_lost();
}

#[test]
#[ignore = "WORDPERCH_OLDER_SERVER names a server from before #349, and the content helper is beside both"]
fn a_backup_made_by_an_older_server_works_on_a_fresh_one() {
    let older = std::env::var("WORDPERCH_OLDER_SERVER").unwrap();
    let fresh = Lived::on(&older)
        .with_a_voice()
        .stopped()
        .by_command(plugin::BUILT.into());
    let named = format!("{COME_BACK}Kavita, Your own voice service.");
    assert!(fresh.told.contains(&named), "{}", fresh.told);
    fresh.works();
    fresh.lived.server.adds_storage();
    fresh.copies_again();
}

#[test]
#[ignore = "WORDPERCH_OLDER_SERVER names a server from before #349, and the content helper is beside both"]
fn a_copy_an_older_server_put_in_storage_works_on_an_empty_one() {
    let older = std::env::var("WORDPERCH_OLDER_SERVER").unwrap();
    let fresh = Lived::on(&older).with_a_voice().stopped().by_storage();
    fresh.works();
    assert_eq!(
        fresh.lived.server.plugin("s3-storage")["state"],
        "INSTALLED",
        "the plugin the copy came through stays"
    );
    fresh.copies_again();
}
