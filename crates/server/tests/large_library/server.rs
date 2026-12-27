use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_store::DATABASE_FILE;
use wordperch_store::rusqlite::Connection;
use wordperch_testkit::large::{KEYS, LargeKavita, Library};

pub(crate) const PAGE: usize = 7;
const PATIENCE: Duration = Duration::from_secs(90);
const LONG_AGO: i64 = 1;
pub(crate) const PASSPHRASE: &str = "Nine quiet lamps along the quay.";

pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) head: String,
    pub(crate) body: Vec<u8>,
}

impl Reply {
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    }

    pub(crate) fn session(&self) -> String {
        let cookie = self.header("set-cookie").unwrap();
        cookie.split(';').next().unwrap().to_owned()
    }
}

pub(crate) struct Server {
    pub(crate) kavita: LargeKavita,
    pub(crate) readers: [String; 2],
    pub(crate) owner: Reply,
    pub(crate) claim: String,
    port: u16,
    process: Option<Child>,
    dir: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(mut process) = self.process.take() {
            drop(process.kill());
            drop(process.wait());
        }
    }
}

impl Server {
    pub(crate) fn started(books: usize) -> Self {
        Self::holding(Library::generate(books, 77))
    }

    pub(crate) fn holding(library: Library) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("web");
        for name in [
            "index.html",
            "flutter_bootstrap.js",
            "main.dart.js",
            "canvaskit/canvaskit.js",
            "canvaskit/canvaskit.wasm",
            "assets/AssetManifest.bin.json",
            "assets/FontManifest.json",
        ] {
            let content: &[u8] = match name {
                "index.html" => b"wordperch-flutter-reader flutter_bootstrap.js",
                "canvaskit/canvaskit.wasm" => &[0, 97, 115, 109, 1, 0, 0, 0],
                _ => b"x",
            };
            fs::create_dir_all(web.join(name).parent().unwrap()).unwrap();
            fs::write(web.join(name), content).unwrap();
        }
        let helper = dir.path().join("content-helper");
        let unreadable = r#"{"status":"failed","code":"invalid_cover"}"#;
        fs::write(&helper, format!("#!/bin/sh\nread -r _\nprintf '%s' '{unreadable}'\n")).unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        let port = wordperch_testkit::port::unclaimed();
        let mut server = Self {
            kavita: LargeKavita::start(library).unwrap(),
            readers: [String::new(), String::new()],
            owner: Reply {
                status: 0,
                head: String::new(),
                body: Vec::new(),
            },
            claim: String::new(),
            port,
            process: None,
            dir,
        };
        assert!(server.command(&["admin", "init-key"]).status().unwrap().success());
        let claim = server.command(&["admin", "claim"]).output().unwrap();
        String::from_utf8(claim.stdout)
            .unwrap()
            .trim()
            .clone_into(&mut server.claim);
        server.process = Some(server.command(&[]).spawn().unwrap());
        server.until("the server answers", || {
            server
                .send("GET", "setup/status", "", None)
                .is_some_and(|r| r.status == 200)
        });
        server.owner = server.post("setup/claim", "", &json!({"code": server.claim, "name": "Owner"}));
        assert_eq!(server.owner.status, 201);
        let owner = format!("cookie: {}\r\n", server.owner.session());
        for (n, key) in KEYS.iter().enumerate() {
            let username = format!("reader-{n}");
            let invited = server.post("admin/account-invitations", &owner, &json!({"username": username}));
            assert_eq!(invited.status, 200, "{}", invited.json());
            let account = json!({"username": username, "password": PASSPHRASE, "invitation": invited.json()["code"]});
            let made = server.post("auth/enroll", "", &account);
            assert_eq!(made.status, 200, "{}", made.json());
            server.readers[n] = made.session();
            let reader = format!("cookie: {}\r\n", server.readers[n]);
            let connected = server
                .send(
                    "PUT",
                    "me/credentials/library/kavita",
                    &reader,
                    Some(&json!({ "secret": key })),
                )
                .unwrap();
            assert_eq!(connected.status, 200, "{}", connected.json());
            server.get(n, "books");
        }
        server.settled();
        server
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn command(&self, args: &[&str]) -> Command {
        let root = self.dir.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
        command
            .args(args)
            .current_dir(root)
            .env("WORDPERCH_STATE_DIR", self.state())
            .env("WORDPERCH_ASSETS_DIR", root.join("assets"))
            .env("WORDPERCH_KEY_FILE", root.join("key"))
            .env("WORDPERCH_WEB_DIR", root.join("web"))
            .env("WORDPERCH_CONTENT_HELPER", root.join("content-helper"))
            .env(
                "WORDPERCH_SHELF_DIR",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/shelf"),
            )
            .env("WORDPERCH_PORT", self.port.to_string())
            .env("WORDPERCH_KAVITA_URL", self.kavita.base())
            .env("WORDPERCH_ALLOW_PRIVATE_HTTP", "true")
            .env("WORDPERCH_CATALOG_PAGE_SIZE", PAGE.to_string())
            .env("WORDPERCH_NIGHTLY_BACKUPS", "off")
            .env("WORDPERCH_UPDATE_CHECK", "off")
            .env("WORDPERCH_OUTSIDE_SOURCES", "off")
            .stderr(Stdio::inherit());
        for unset in [
            "WORDPERCH_PUBLIC_ORIGIN",
            "WORDPERCH_BASE_PATH",
            "WORDPERCH_LOCAL_PORT",
            "WORDPERCH_BIND_ADDRESS",
            "WORDPERCH_BACKUP_DIR",
        ] {
            command.env_remove(unset);
        }
        command
    }

    pub(crate) fn until(&self, what: &str, done: impl Fn() -> bool) {
        let begun = Instant::now();
        while !done() {
            assert!(begun.elapsed() < PATIENCE, "waited too long: {what} on {}", self.port);
            pause();
        }
    }

    pub(crate) fn send(&self, method: &str, path: &str, headers: &str, body: Option<&Value>) -> Option<Reply> {
        self.exchange(method, &format!("/api/v2/{path}"), headers, body)
    }

    pub(crate) fn exchange(&self, method: &str, target: &str, headers: &str, body: Option<&Value>) -> Option<Reply> {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).ok()?;
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let body = body.map_or_default(Value::to_string);
        let request = format!(
            "{method} {target} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\n\
             {headers}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len(),
            port = self.port,
        );
        socket.write_all(request.as_bytes()).ok()?;
        let mut answer = Vec::new();
        socket.read_to_end(&mut answer).ok()?;
        let end = answer.windows(4).position(|four| four == b"\r\n\r\n")?;
        let head = String::from_utf8(answer[..end].to_vec()).ok()?;
        Some(Reply {
            status: head.split(' ').nth(1)?.parse().ok()?,
            head,
            body: answer[end + 4..].to_vec(),
        })
    }

    pub(crate) fn post(&self, path: &str, headers: &str, body: &Value) -> Reply {
        self.send("POST", path, headers, Some(body)).unwrap()
    }

    pub(crate) fn act(&self, reader: usize, path: &str, body: &Value) -> Reply {
        self.post(path, &format!("cookie: {}\r\n", self.readers[reader]), body)
    }

    pub(crate) fn agent(&self, secret: &str, tool: &str, arguments: &Value) -> Value {
        let asked = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        let headers = format!("authorization: Bearer {secret}\r\naccept: application/json, text/event-stream\r\n");
        self.exchange("POST", "/mcp", &headers, Some(&asked)).unwrap().json()
    }

    pub(crate) fn ask(&self, reader: usize, path: &str, headers: &str) -> Reply {
        let cookie = format!("cookie: {}\r\n{headers}", self.readers[reader]);
        self.send("GET", path, &cookie, None).unwrap()
    }

    pub(crate) fn get(&self, reader: usize, path: &str) -> Value {
        let reply = self.ask(reader, path, "");
        assert_eq!(reply.status, 200, "{path}: {}", reply.json());
        reply.json()
    }

    pub(crate) fn database(&self) -> Connection {
        let db = Connection::open(self.state().join(DATABASE_FILE)).unwrap();
        db.busy_timeout(PATIENCE).unwrap();
        db
    }

    pub(crate) fn count(&self, sql: &str) -> i64 {
        self.database().query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn settled(&self) {
        self.until("both readers' catalogs are in", || {
            self.count("SELECT count(*) FROM catalog_sync WHERE finished_at IS NOT NULL") == 2
        });
        self.until("no sync is left", || self.unfinished() == 0);
    }

    pub(crate) fn unfinished(&self) -> i64 {
        self.count(
            "SELECT count(*) FROM server_job WHERE kind='catalog_sync' AND state IN ('queued','running','paused')",
        )
    }

    pub(crate) fn covers_checked(&self) {
        let jobs = "SELECT count(*) FROM server_job WHERE kind='cover_check' AND state";
        self.until("every cover is checked", || {
            assert_eq!(self.count(&format!("{jobs}='failed'")), 0, "a cover check failed");
            self.count(&format!("{jobs} IN ('queued','running')")) == 0
                && self.count(&format!("{jobs}='done'")) > 0
                && self
                    .count("SELECT count(*) FROM catalog_book WHERE copy_id NOT IN (SELECT copy_id FROM cover_check)")
                    == 0
        });
    }

    pub(crate) fn begin_refresh(&self) {
        self.database()
            .execute("UPDATE catalog_sync SET started_at=?1, finished_at=?1", [LONG_AGO])
            .unwrap();
        self.get(0, "books");
    }

    pub(crate) fn refreshed(&self) {
        self.until("the refresh is done", || {
            self.count("SELECT max(finished_at) FROM catalog_sync") > LONG_AGO && self.unfinished() == 0
        });
    }

    pub(crate) fn refresh(&self) {
        self.begin_refresh();
        self.refreshed();
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test polls another process and has nothing to wait on"
)]
pub(crate) fn pause() {
    std::thread::sleep(Duration::from_millis(25));
}
