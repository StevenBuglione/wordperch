#![cfg(test)]

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_store::replace::{Phase, STAGED, Status, record};
use wordperch_store::rusqlite::Connection;
use wordperch_store::{DATABASE_FILE, snapshot};

#[path = "restores/access.rs"]
mod access;
#[path = "restores/copying.rs"]
mod copying;
#[path = "restores/elsewhere.rs"]
mod elsewhere;
#[path = "restores/large.rs"]
mod large;
#[path = "restores/plugin.rs"]
mod plugin;
#[path = "restores/problems.rs"]
mod problems;
#[path = "../../store/tests/common/readers.rs"]
mod readers;
#[path = "restores/real.rs"]
mod real;
#[path = "../../store/tests/common/restored.rs"]
mod restored;
#[path = "restores/stepped_back.rs"]
mod stepped_back;
#[path = "restores/upgraded.rs"]
mod upgraded;
#[path = "restores/versions.rs"]
mod versions;

const BOOK: &[u8] = b"A synthetic book";
const LATER_BOOK: &[u8] = b"A synthetic book added later";
const READER: &str = "readerreaderreaderreaderreaderreaderreader1";
const PATIENCE: Duration = Duration::from_secs(150);

struct Reply {
    status: u16,
    head: String,
    body: Value,
}

struct Server {
    _dir: tempfile::TempDir,
    root: PathBuf,
    program: PathBuf,
    port: u16,
    owner: String,
    process: Option<Child>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("{}", self.log());
        }
        if let Some(mut process) = self.process.take() {
            drop(process.kill());
            drop(process.wait());
        }
    }
}

fn web(folder: &Path) {
    let files: [(&str, &[u8]); 7] = [
        ("index.html", b"wordperch-flutter-reader flutter_bootstrap.js"),
        ("flutter_bootstrap.js", b"x"),
        ("main.dart.js", b"x"),
        ("canvaskit/canvaskit.js", b"x"),
        ("canvaskit/canvaskit.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]),
        ("assets/AssetManifest.bin.json", b"x"),
        ("assets/FontManifest.json", b"x"),
    ];
    for (name, bytes) in files {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

impl Server {
    fn claimed() -> Self {
        let server = Self::empty();
        server.fill();
        server
    }

    fn empty() -> Self {
        let server = Self::begun(plugin::BUILT.into(), |_| {});
        server.adds_storage();
        server
    }

    fn begun(program: PathBuf, prepare: impl FnOnce(&Self)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let port = wordperch_testkit::port::unclaimed();
        let mut server = Self {
            root: dir.path().to_owned(),
            program,
            _dir: dir,
            port,
            owner: String::new(),
            process: None,
        };
        web(&server.root.join("web"));
        assert!(server.command(&["admin", "init-key"]).status().unwrap().success());
        prepare(&server);
        let asked = |verb| server.command(&["admin", verb]).output().unwrap();
        let code = Some(asked("claim")).filter(|code| code.status.success());
        let code = code.unwrap_or_else(|| asked("recover"));
        let code = String::from_utf8(code.stdout).unwrap().trim().to_owned();
        server.start();
        let claimed = server.ask(
            "POST",
            "setup/claim",
            None,
            Some(&json!({"code": code, "name": "Owner"})),
        );
        assert_eq!(claimed.status, 201, "{}", claimed.body);
        let cookie = claimed
            .head
            .lines()
            .find_map(|line| line.split_once("wordperch-owner=").map(|(_, rest)| rest));
        let value = cookie.unwrap().split(';').next().unwrap();
        server.owner = format!("wordperch-owner={value}");
        server
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn backups(&self) -> PathBuf {
        self.state().join("backups")
    }

    fn log(&self) -> String {
        fs::read_to_string(self.root.join("log")).unwrap_or_default()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(&self.root)
            .env("WORDPERCH_STATE_DIR", self.state())
            .env("WORDPERCH_ASSETS_DIR", self.root.join("assets"))
            .env("WORDPERCH_KEY_FILE", self.root.join("key"))
            .env("WORDPERCH_WEB_DIR", self.root.join("web"))
            .env("WORDPERCH_PORT", self.port.to_string())
            .env("WORDPERCH_NIGHTLY_BACKUPS", "off")
            .env("WORDPERCH_SHELF_DIR", plugin::shelf_of(&self.program))
            .env("WORDPERCH_ALLOW_PRIVATE_HTTP", "true")
            .env("WORDPERCH_UPDATE_CHECK", "off")
            .env("WORDPERCH_OUTSIDE_SOURCES", "off")
            .stderr(Stdio::inherit());
        for unset in [
            "WORDPERCH_PUBLIC_ORIGIN",
            "WORDPERCH_BASE_PATH",
            "WORDPERCH_LOCAL_PORT",
            "WORDPERCH_BIND_ADDRESS",
            "WORDPERCH_BACKUP_DIR",
            "WORDPERCH_KAVITA_URL",
        ] {
            command.env_remove(unset);
        }
        command
    }

    fn start(&mut self) {
        let log = fs::File::options()
            .create(true)
            .append(true)
            .open(self.root.join("log"))
            .unwrap();
        let mut command = self.command(&[]);
        command.stdout(log.try_clone().unwrap()).stderr(log);
        self.process = Some(command.spawn().unwrap());
        self.until("the server answers", || {
            self.try_ask("GET", "setup/status", None, None)
                .is_some_and(|reply| reply.status == 200)
        });
    }

    fn stop(&mut self) {
        let mut process = self.process.take().unwrap();
        let sent = Command::new("kill")
            .args(["-TERM", &process.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
        let begun = Instant::now();
        while begun.elapsed() < PATIENCE {
            if let Some(status) = process.try_wait().unwrap() {
                assert!(status.success(), "{status}");
                return;
            }
            pause();
        }
        drop(process.kill());
        drop(process.wait());
        assert!(begun.elapsed() < PATIENCE, "the server didn't stop");
    }

    fn same_process(&mut self) -> bool {
        self.process
            .as_mut()
            .is_some_and(|process| process.try_wait().unwrap().is_none())
    }

    fn until(&self, what: &str, mut done: impl FnMut() -> bool) {
        let begun = Instant::now();
        while !done() {
            assert!(begun.elapsed() < PATIENCE, "waited too long: {what} on {}", self.port);
            pause();
        }
    }

    fn try_ask(&self, method: &str, path: &str, cookie: Option<&str>, body: Option<&Value>) -> Option<Reply> {
        let origin = format!("origin: http://127.0.0.1:{}\r\n", self.port);
        self.send(method, path, &origin, cookie, body)
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        headers: &str,
        cookie: Option<&str>,
        body: Option<&Value>,
    ) -> Option<Reply> {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).ok()?;
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let body = body.map_or_default(Value::to_string);
        let cookie = cookie.map_or_default(|cookie| format!("cookie: {cookie}\r\n"));
        let request = format!(
            "{method} /api/v2/{path} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n{headers}{cookie}content-type: \
             application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            self.port,
            body.len(),
        );
        socket.write_all(request.as_bytes()).ok()?;
        let mut answer = String::new();
        socket.read_to_string(&mut answer).ok()?;
        let (head, body) = answer.split_once("\r\n\r\n")?;
        Some(Reply {
            status: head.split(' ').nth(1)?.parse().ok()?,
            head: head.to_owned(),
            body: serde_json::from_str(body).unwrap_or(Value::Null),
        })
    }

    fn ask(&self, method: &str, path: &str, cookie: Option<&str>, body: Option<&Value>) -> Reply {
        self.try_ask(method, path, cookie, body).unwrap()
    }

    fn as_owner(&self, method: &str, path: &str) -> Reply {
        self.ask(method, path, Some(&self.owner), None)
    }

    fn sql(&self, sql: &str) {
        let db = Connection::open(self.state().join(DATABASE_FILE)).unwrap();
        db.busy_timeout(PATIENCE).unwrap();
        db.execute_batch(sql).unwrap();
    }

    fn list(&self, sql: &str) -> Vec<String> {
        let db = Connection::open(self.state().join(DATABASE_FILE)).unwrap();
        db.busy_timeout(PATIENCE).unwrap();
        let mut query = db.prepare(sql).unwrap();
        query
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn book(&self, bytes: &[u8]) -> PathBuf {
        let digest = digest(std::str::from_utf8(bytes).unwrap());
        self.root.join(format!("assets/originals/{digest}.epub"))
    }

    fn keep_book(&self, bytes: &[u8]) -> String {
        let path = self.book(bytes);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        snapshot::file_digest(&path).unwrap()
    }

    fn add_book(&self, id: &str, bytes: &[u8]) {
        let digest = self.keep_book(bytes);
        self.sql(&format!(
            "INSERT INTO library_series(id) VALUES('series-{id}');
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
               VALUES('{id}','series-{id}','{digest}','wp-epub-text-1');"
        ));
    }

    fn fill(&self) {
        let verifier = digest(READER);
        self.sql(&format!(
            "INSERT INTO library_connection(id, generation, base_url)
               VALUES('c1',1,'http://127.0.0.1:1'),('c2',2,'folder:shelf');
             INSERT INTO library_active_source(singleton, connection_id) VALUES(1,'c1');
             INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
               VALUES('c2','shelf','Shelf','folder',1,x'01',1);
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
               VALUES('ann','c1','1','Ann',x'01',1);
             INSERT INTO reader_preference(principal_id,name,value,updated_at) VALUES('ann','theme','before',1);
             INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(x'{verifier}','ann',99999999999);"
        ));
        self.add_book("first", BOOK);
    }

    fn change(&self) {
        self.sql("UPDATE reader_preference SET value='after' WHERE name='theme'");
        self.add_book("later", LATER_BOOK);
        fs::remove_file(self.book(BOOK)).unwrap();
    }

    fn theme(&self) -> String {
        self.list("SELECT value FROM reader_preference WHERE name='theme'")
            .remove(0)
    }

    fn editions(&self) -> Vec<String> {
        self.list("SELECT id FROM reading_edition ORDER BY id")
    }

    fn back_up(&self) -> String {
        assert_eq!(self.as_owner("POST", "admin/jobs/backup").status, 200);
        self.until("the backup is made", || {
            let found = self.as_owner("GET", "admin/backups").body;
            found["running"].is_null() && found["backups"].as_array().is_some_and(|all| !all.is_empty())
        });
        self.newest("manual")
    }

    fn newest(&self, origin: &str) -> String {
        let found = self.as_owner("GET", "admin/backups").body;
        let all = found["backups"].as_array().unwrap();
        let newest = all.iter().find(|backup| backup["origin"] == origin).unwrap();
        newest["name"].as_str().unwrap().to_owned()
    }

    fn restored(&self) -> Value {
        let answer = std::cell::RefCell::new(Value::Null);
        self.until("the restore ends", || {
            let Some(reply) = self.try_ask("GET", "admin/backups", Some(&self.owner), None) else {
                return false;
            };
            if reply.status != 200 {
                return false;
            }
            let ended = matches!(reply.body["restore"]["state"].as_str(), Some("done" | "failed"));
            *answer.borrow_mut() = reply.body["restore"].clone();
            ended
        });
        answer.into_inner()
    }

    fn restore(&self, name: &str) -> Value {
        let begun = self.as_owner("POST", &format!("admin/backups/{name}/restore"));
        assert_eq!(begun.status, 202, "{}", begun.body);
        assert_eq!(begun.body["restore"]["backup"], name);
        self.restored()
    }

    fn everyone_is_signed_in(&self) {
        assert_eq!(self.as_owner("GET", "admin/jobs").status, 200);
        let reader = format!("wordperch-reader={READER}");
        assert_eq!(self.ask("GET", "jobs", Some(&reader), None).status, 200);
        assert_eq!(
            self.ask("GET", "jobs", Some("wordperch-reader=nobody"), None).status,
            401
        );
    }
}

fn digest(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for byte in wordperch_crypto::tokens::verifier(text) {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test polls another process and has nothing to wait on"
)]
fn pause() {
    std::thread::sleep(Duration::from_millis(50));
}

#[test]
fn a_restore_brings_the_backup_back_and_keeps_everyone_signed_in() {
    let mut server = Server::claimed();
    server.everyone_is_signed_in();
    let backup = server.back_up();
    server.change();
    let ended = server.restore(&backup);
    assert_eq!((&ended["state"], &ended["backup"]), (&json!("done"), &json!(backup)));
    assert_eq!(ended["reason"], Value::Null);
    assert_eq!(
        (server.theme(), server.editions()),
        ("before".into(), vec!["first".to_owned()])
    );
    assert_eq!(fs::read(server.book(BOOK)).unwrap(), BOOK);
    server.everyone_is_signed_in();
    assert!(server.same_process(), "it restarted without leaving its process");

    let undo = server.newest("before-restore");
    let ended = server.restore(&undo);
    assert_eq!(ended["state"], "done");
    assert_eq!(server.theme(), "after");
    assert_eq!(server.editions(), ["first", "later"]);
    server.everyone_is_signed_in();

    let left = server.as_owner("DELETE", &format!("admin/backups/{backup}"));
    assert_eq!(left.status, 200);
    assert!(!server.backups().join(&backup).exists());
    assert_eq!(server.list("PRAGMA integrity_check"), ["ok"]);
    server.stop();
}

#[test]
fn a_damaged_backup_changes_nothing_and_the_server_keeps_serving() {
    let server = Server::claimed();
    let backup = server.back_up();
    server.change();
    let database = server.backups().join(&backup).join(DATABASE_FILE);
    let mut bytes = fs::read(&database).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    fs::write(&database, bytes).unwrap();
    let ended = server.restore(&backup);
    assert_eq!(
        (&ended["state"], &ended["reason"]),
        (&json!("failed"), &json!("backup_damaged"))
    );
    assert!(ended["advice"].as_str().unwrap().starts_with("This backup is damaged"));
    assert_eq!(server.theme(), "after");
    assert!(!server.state().join(STAGED).exists());
    server.everyone_is_signed_in();
    let again = server.as_owner("POST", &format!("admin/backups/{backup}/restore"));
    assert_eq!(again.status, 202, "a failed restore can be tried again");
    assert_eq!(server.restored()["state"], "failed");
}

#[test]
fn a_restored_database_that_cannot_start_gives_the_previous_one_back() {
    let mut server = Server::claimed();
    let backup = server.back_up();
    server.change();
    server.stop();
    let staged = server.state().join(STAGED);
    fs::create_dir(&staged).unwrap();
    fs::copy(
        server.backups().join(&backup).join(DATABASE_FILE),
        staged.join(DATABASE_FILE),
    )
    .unwrap();
    Connection::open(staged.join(DATABASE_FILE))
        .unwrap()
        .execute_batch("UPDATE flyway_schema_history SET checksum = checksum + 1 WHERE version = '1'")
        .unwrap();
    fs::write(staged.join("ready"), b"").unwrap();
    record(&server.state(), &Status::new(backup.clone(), Phase::Restarting, None)).unwrap();
    server.start();
    let ended = server.restored();
    assert_eq!(
        (&ended["state"], &ended["reason"]),
        (&json!("failed"), &json!("restore_not_started"))
    );
    assert_eq!(server.theme(), "after");
    assert_eq!(server.editions(), ["first", "later"]);
    server.everyone_is_signed_in();
    fs::write(server.book(BOOK), BOOK).unwrap();
    let ended = server.restore(&backup);
    assert_eq!(ended["state"], "done", "a good backup still works afterwards");
    assert_eq!(server.theme(), "before");
}

#[test]
fn only_the_signed_in_owner_restores_or_deletes_a_backup() {
    let server = Server::claimed();
    let backup = server.back_up();
    let restore = format!("admin/backups/{backup}/restore");
    let delete = format!("admin/backups/{backup}");
    let made = server.ask(
        "POST",
        "admin/keys",
        Some(&server.owner),
        Some(&json!({"label": "Script", "scopes": ["admin"]})),
    );
    assert_eq!(made.status, 201, "{}", made.body);
    let secret = made.body["secret"].as_str().unwrap();
    let key = format!("authorization: Bearer {secret}\r\n");
    for (method, path) in [("POST", &restore), ("DELETE", &delete)] {
        let elsewhere = server.send(
            method,
            path,
            "origin: https://elsewhere.example\r\n",
            Some(&server.owner),
            None,
        );
        assert_eq!(elsewhere.unwrap().status, 403, "{method} from another site");
        let nobody = server.ask(method, path, None, None);
        assert!(
            [401, 403].contains(&nobody.status),
            "{method} signed out: {}",
            nobody.status
        );
        let script = server.send(method, path, &key, None, None).unwrap();
        assert!(
            [401, 403].contains(&script.status),
            "{method} with a key: {}",
            script.status
        );
    }
    assert_eq!(
        server.send("GET", "admin/backups", &key, None, None).unwrap().status,
        200
    );
    for name in [
        "wordperch-20200101-000000",
        "..",
        "%2e%2e%2fbackups",
        "wordperch.sqlite3",
    ] {
        for (method, tail) in [("POST", "/restore"), ("DELETE", "")] {
            let reply = server.as_owner(method, &format!("admin/backups/{name}{tail}"));
            assert_eq!(reply.status, 404, "{method} {name}");
        }
    }
    let found = server.as_owner("GET", "admin/backups").body;
    assert_eq!(found["backups"].as_array().unwrap().len(), 1);
    assert_eq!((&found["restore"], &found["nightly"]), (&Value::Null, &json!(false)));
    assert_eq!(server.theme(), "before");
}

#[test]
fn alerts_and_updates_are_quiet_on_a_healthy_server() {
    let server = Server::claimed();
    let update = server.as_owner("GET", "admin/server-update");
    assert_eq!(update.status, 200);
    assert_eq!(
        (&update.body["newer"], &update.body["checks"], &update.body["latest"]),
        (&json!(false), &json!(false), &Value::Null)
    );
    assert!(
        update.body["current"]
            .as_str()
            .is_some_and(|version| !version.is_empty())
    );
    let alerts = server.as_owner("GET", "admin/alerts");
    assert_eq!(alerts.status, 200);
    server.sql("INSERT INTO server_alert(kind,subject,name,since) VALUES('approval_waiting','org.example:x','Maps',5)");
    let one = server.ask(
        "POST",
        "admin/alerts/server_update:9.9.9/snooze",
        Some(&server.owner),
        None,
    );
    assert_eq!(one.status, 404);
    assert!([401, 403].contains(&server.ask("GET", "admin/alerts", None, None).status));
}

#[test]
fn an_alert_put_off_is_kept_apart_from_the_others() {
    let server = Server::claimed();
    server.sql("INSERT INTO server_alert(kind,subject,name,since) VALUES('approval_waiting','org.example:x','Maps',5)");
    let maps = "approval_waiting:org.example:x";
    let put_off = server.ask(
        "POST",
        &format!("admin/alerts/{maps}/snooze"),
        Some(&server.owner),
        None,
    );
    assert_eq!(put_off.status, 200);
    let kept = put_off.body["setAside"].as_array().unwrap();
    assert!(kept.iter().any(|alert| alert["id"] == maps && alert["name"] == "Maps"));
    assert!(
        put_off.body["alerts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|alert| alert["id"] != maps)
    );
}
