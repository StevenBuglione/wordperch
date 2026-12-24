#![cfg(test)]

use workspace_hack as _;

use std::cell::RefCell;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_manager::Elsewhere;
use wordperch_manager_api::{Agent as _, AgentAccess, Call, Code, Connect, Need, Problem};

const PATIENCE: Duration = Duration::from_secs(90);

struct Server {
    folder: tempfile::TempDir,
    port: u16,
    owner: String,
    process: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.process.kill());
        drop(self.process.wait());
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

#[expect(
    clippy::disallowed_methods,
    reason = "the test polls another process and has nothing to wait on"
)]
fn pause() {
    std::thread::sleep(Duration::from_millis(50));
}

fn program(root: &Path, port: u16, words: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
    command
        .args(words)
        .current_dir(root)
        .env("WORDPERCH_STATE_DIR", root.join("state"))
        .env("WORDPERCH_ASSETS_DIR", root.join("assets"))
        .env("WORDPERCH_KEY_FILE", root.join("key"))
        .env("WORDPERCH_WEB_DIR", root.join("web"))
        .env("WORDPERCH_PORT", port.to_string())
        .env("WORDPERCH_NIGHTLY_BACKUPS", "off")
        .env("WORDPERCH_UPDATE_CHECK", "off")
        .env_remove("WORDPERCH_PUBLIC_ORIGIN");
    command
}

fn send(port: u16, (method, path): (&str, &str), cookie: &str, body: &Value) -> Option<(u16, String, Value)> {
    let mut socket = TcpStream::connect(("127.0.0.1", port)).ok()?;
    socket.set_read_timeout(Some(PATIENCE)).unwrap();
    let body = body.to_string();
    let request = format!(
        "{method} /api/v2/{path} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\n\
         cookie: {cookie}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len(),
    );
    socket.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    socket.read_to_string(&mut answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let status = head.split(' ').nth(1)?.parse().ok()?;
    Some((
        status,
        head.to_owned(),
        serde_json::from_str(body).unwrap_or(Value::Null),
    ))
}

impl Server {
    fn begun() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let port = wordperch_testkit::port::unclaimed();
        web(&root.join("web"));
        assert!(program(root, port, &["admin", "init-key"]).status().unwrap().success());
        let code = program(root, port, &["admin", "claim"]).output().unwrap().stdout;
        let code = String::from_utf8(code).unwrap();
        let process = program(root, port, &[])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Self {
            folder,
            port,
            owner: String::new(),
            process,
        };
        let begun = Instant::now();
        while send(port, ("GET", "setup/status"), "", &Value::Null).is_none_or(|reply| reply.0 != 200) {
            assert!(begun.elapsed() < PATIENCE, "the server didn't answer");
            pause();
        }
        let claim = json!({ "code": code.trim(), "name": "Owner" });
        let (status, head, body) = send(port, ("POST", "setup/claim"), "", &claim).unwrap();
        assert_eq!(status, 201, "{body}");
        let (_, cookie) = head.split_once("wordperch-owner=").unwrap();
        server.owner = format!("wordperch-owner={}", cookie.split(';').next().unwrap());
        server
    }

    fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn as_owner(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let (status, _, body) = send(self.port, (method, path), &self.owner, body).unwrap();
        (status, body)
    }

    fn decides(&self, need: &Need, action: &str) {
        let (_, code) = need.link.split_once("/reader/#/agent?code=").unwrap();
        assert_eq!(need.code.as_deref(), Some(code));
        let code = json!({ "code": code });
        let (status, seen) = self.as_owner("POST", "admin/agent-requests/review", &code);
        assert_eq!((status, &seen["name"]), (200, &json!("Agent on study")));
        let mut decision = code;
        if action == "approve" {
            decision["expiresInDays"] = 30.into();
        }
        let path = format!("admin/agent-requests/{}/{action}", seen["id"].as_str().unwrap());
        assert_eq!(self.as_owner("POST", &path, &decision).0, 204);
    }

    fn agent(&self) -> Elsewhere {
        Elsewhere::at(self.folder.path().join("ada/agents"))
    }

    fn asks(&self, waits: bool) -> Connect {
        Connect {
            address: self.address(),
            name: "Agent on study".to_owned(),
            waits,
        }
    }

    fn connects(&self, action: &str) -> Result<AgentAccess, Problem> {
        let shown = RefCell::new(0);
        let answered = self.agent().connect(&self.asks(true), &|need| {
            *shown.borrow_mut() += 1;
            self.decides(need, action);
        });
        assert_eq!(*shown.borrow(), 1, "the person is asked once");
        answered
    }

    fn calls(&self, method: &str, path: &str) -> Result<Value, Problem> {
        let call = Call {
            address: self.address(),
            method: method.to_owned(),
            path: path.to_owned(),
            body: None,
        };
        self.agent().call(&call).map(|answer| answer.reply)
    }
}

#[test]
fn an_approved_agent_looks_after_a_server_elsewhere_until_an_admin_removes_it() {
    let server = Server::begun();
    let problem = server.calls("GET", "/api/v2/admin/overview").unwrap_err();
    assert_eq!(problem.code, Code::AgentNotConnected);

    let access = server.connects("approve").unwrap();
    assert!(access.approved && access.person.is_none());
    let lasts = access.ends_at.unwrap() - wordperch_store::now();
    assert!((29 * 86_400..=30 * 86_400).contains(&lasts), "{lasts}");
    assert!(server.calls("GET", "/api/v2/admin/overview").unwrap().is_object());
    for path in ["/api/v2/admin/keys", "/api/v2/notebook", "/api/v2/books"] {
        assert_eq!(
            server.calls("GET", path).unwrap_err().code,
            Code::AgentCallRefused,
            "{path}"
        );
    }

    let again = server
        .agent()
        .connect(&server.asks(true), &|_| panic!("it is approved already"))
        .unwrap();
    assert_eq!(again, access);
    let shown = serde_json::to_string(&access).unwrap();
    assert!(!shown.contains("wpk_"), "the key is never shown");

    let (_, keys) = server.as_owner("GET", "admin/keys", &Value::Null);
    assert_eq!(keys["keys"][0]["label"], "Agent on study");
    let key = format!("admin/keys/{}", keys["keys"][0]["id"].as_str().unwrap());
    assert_eq!(server.as_owner("DELETE", &key, &Value::Null).0, 204);
    let problem = server.calls("GET", "/api/v2/admin/overview").unwrap_err();
    assert_eq!(problem.code, Code::AgentAccessEnded);
    assert!(server.connects("approve").unwrap().approved, "it can be approved again");
    assert!(server.agent().forget(&server.address()).unwrap().forgotten);
}

#[test]
fn a_refused_agent_holds_nothing_and_a_waiting_one_keeps_its_code() {
    let server = Server::begun();
    let first = server.agent().connect(&server.asks(false), &|_| ()).unwrap();
    let second = server.agent().connect(&server.asks(false), &|_| ()).unwrap();
    assert!(!first.approved);
    assert_eq!(first, second, "the same link while it works");
    assert_eq!(server.connects("refuse").unwrap_err().code, Code::AgentRefused);
    assert!(!server.agent().forget(&server.address()).unwrap().forgotten);
}
