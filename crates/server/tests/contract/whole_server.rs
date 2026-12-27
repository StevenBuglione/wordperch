#![expect(clippy::indexing_slicing, reason = "a missing field fails the test")]

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_agents::images::{FileLedger, ImageFacts, ImageLedger as _, LedgerEntry};
use wordperch_testkit::engine::{ANY_IMAGE, FakeEngine, Program, Reaction, Transcript};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::common::{command, id};
use super::opencode::StandIn;
use crate::support::router::{self, MODEL, Router};

const PATIENCE: Duration = Duration::from_secs(180);
const ACCOUNT: &str = "account:openrouter";
const PASSAGE: &str = "The lantern stays lit until morning.";
const EVIDENCE: &str = "lantern stays lit until morning";
const PASSPHRASE: &str = "Nine quiet lamps along the quay.";
const OPENCODE: &str = "localhost/wordperch-opencode:installed";
const NOTE: &str = "5eedd200-0000-4000-8000-000000000207";
const KAVITA_PLUGINS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/shelf");

struct Containers(StandIn);

impl Program for Containers {
    fn start(&self, spec: &Value) -> Option<Transcript> {
        let words = command(spec);
        if words == ["acp"] {
            Some(self.0.agent())
        } else if words.iter().any(|word| word == "-body") {
            Some(self.0.relay(spec))
        } else if words.iter().any(|word| word == "-listen") {
            Some(Transcript::new(0).held())
        } else if spec["Entrypoint"].to_string().contains("bridge") {
            Some(Transcript::new(0).stdout("{\"event\":\"start\"}\n").held())
        } else {
            None
        }
    }

    fn read(&self, spec: &Value, line: &[u8]) -> Reaction {
        self.0.read(spec, line)
    }
}

enum Podman {
    Answers,
    Missing,
    CannotStart,
    NeverAnswers,
}

struct Server {
    folder: tempfile::TempDir,
    port: u16,
    process: Child,
    engine: FakeEngine,
    router: Arc<Router>,
    library: FakeKavita,
    _unanswered: UnixListener,
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.process.kill());
        drop(self.process.wait());
    }
}

fn put(path: &Path, content: &[u8], mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn web(folder: &Path) {
    let empty_module: &[u8] = &[0, 97, 115, 109, 1, 0, 0, 0];
    for (name, content) in [
        (
            "index.html",
            b"wordperch-flutter-reader flutter_bootstrap.js".as_slice(),
        ),
        ("flutter_bootstrap.js", b"x"),
        ("main.dart.js", b"x"),
        ("canvaskit/canvaskit.js", b"x"),
        ("canvaskit/canvaskit.wasm", empty_module),
        ("assets/AssetManifest.bin.json", b"x"),
        ("assets/FontManifest.json", b"x"),
    ] {
        put(&folder.join(name), content, 0o644);
    }
}

fn installed(state: &Path, engine: &FakeEngine) {
    let recipe = wordperch_agents::recipes::bundled("opencode").unwrap();
    let facts = ImageFacts {
        image: id(OPENCODE),
        program: "opencode".into(),
        version: recipe.version.clone(),
        revision: "1".into(),
        sha256: "00".repeat(32),
        signed: None,
    };
    engine.image(
        OPENCODE,
        json!({"dev.wordperch.harness": "opencode", "dev.wordperch.harness.version": facts.version,
            "dev.wordperch.harness.revision": facts.revision, "dev.wordperch.harness.sha256": facts.sha256}),
    );
    let entry = LedgerEntry {
        current: facts.image.clone(),
        previous: None,
        facts: std::iter::once((facts.image.clone(), facts)).collect(),
        held: None,
    };
    FileLedger::new(&state.join("agent-images.json"))
        .put("opencode", entry)
        .unwrap();
}

fn programs(root: &Path, engine: &Path, podman: &Podman) {
    let path = std::env::var("PATH").unwrap();
    let begins = match podman {
        Podman::CannotStart => "exit 1\n",
        Podman::Answers | Podman::Missing | Podman::NeverAnswers => "",
    };
    let service = format!(
        "#!/bin/sh\n{begins}PATH='{path}'\nfor word in \"$@\"; do case \"$word\" in\n\
         --socket-property=ListenStream=*) socket=\"${{word#*ListenStream=}}\" ;;\nesac; done\n\
         mkdir -p \"$(dirname \"$socket\")\"\nchmod 700 \"$(dirname \"$socket\")\"\nln '{}' \"$socket\"\n",
        engine.display()
    );
    put(&root.join("bin/systemd-run"), service.as_bytes(), 0o755);
    let installed = ["systemctl", "podman"];
    let present = if matches!(podman, Podman::Missing) { 1 } else { 2 };
    for name in installed.into_iter().take(present) {
        put(&root.join("bin").join(name), b"#!/bin/sh\nexit 0\n", 0o755);
    }
    for name in ["egress", "prepare", "relay", "bridge"] {
        let helper = root.join("helpers").join(format!("{name}-linux-amd64"));
        put(&helper, b"synthetic helper", 0o755);
    }
    put(&root.join("content-helper"), b"#!/bin/sh\nexit 1\n", 0o755);
}

impl Server {
    async fn started() -> Self {
        Self::started_with(&Podman::Answers).await
    }

    async fn started_with(podman: &Podman) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        web(&root.join("web"));
        let router = Arc::new(Router::start().await);
        let engine = FakeEngine::start(root).unwrap();
        engine.program(ANY_IMAGE, Arc::new(Containers(StandIn::quoting(&router, EVIDENCE))));
        installed(&state, &engine);
        let silent = root.join("silent.sock");
        let unanswered = UnixListener::bind(&silent).unwrap();
        let socket = match podman {
            Podman::NeverAnswers => &silent,
            Podman::Answers | Podman::Missing | Podman::CannotStart => engine.socket(),
        };
        programs(root, socket, podman);
        let library = FakeKavita::start().unwrap();
        let port = wordperch_testkit::port::unclaimed();
        let begun = |words: &[&str]| program(root, port, &library, &router).args(words).status().unwrap();
        assert!(begun(&["admin", "init-key"]).success());
        let process = program(root, port, &library, &router).spawn().unwrap();
        let server = Self {
            folder,
            port,
            process,
            engine,
            router,
            library,
            _unanswered: unanswered,
        };
        server.until("the server answers", || {
            server
                .exchange("GET", "setup/status", "", &Value::Null)
                .is_some_and(|(status, ..)| status == 200)
        });
        server
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let begun = Instant::now();
        while !done() {
            assert!(begun.elapsed() < PATIENCE, "waited too long: {what} on {}", self.port);
            pause();
        }
    }

    fn exchange(&self, method: &str, path: &str, cookie: &str, body: &Value) -> Option<(u16, String, String)> {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).ok()?;
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let body = body.to_string();
        let request = format!(
            "{method} /api/v2/{path} HTTP/1.0\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\n\
             cookie: {cookie}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len(),
            port = self.port,
        );
        socket.write_all(request.as_bytes()).ok()?;
        let mut answer = String::new();
        socket.read_to_string(&mut answer).ok()?;
        let (head, body) = answer.split_once("\r\n\r\n")?;
        Some((head.split(' ').nth(1)?.parse().ok()?, head.to_owned(), body.to_owned()))
    }

    fn send(&self, method: &str, path: &str, cookie: &str, body: &Value) -> (String, String) {
        let (status, head, body) = self.exchange(method, path, cookie, body).unwrap();
        assert!((200..300).contains(&status), "{method} {path}: {status} {body}");
        (head, body)
    }

    fn json(&self, method: &str, path: &str, cookie: &str, body: &Value) -> Value {
        serde_json::from_str(&self.send(method, path, cookie, body).1).unwrap_or(Value::Null)
    }

    fn owner(&self) -> String {
        let root = self.folder.path();
        let code = program(root, self.port, &self.library, &self.router)
            .args(["admin", "claim"])
            .stdout(Stdio::piped())
            .output()
            .unwrap();
        let code = String::from_utf8(code.stdout).unwrap();
        let claim = json!({"code": code.trim(), "name": "Owner"});
        session(&self.send("POST", "setup/claim", "", &claim).0)
    }

    fn reader(&self, owner: &str) -> String {
        let invited = self.json("POST", "admin/account-invitations", owner, &json!({"username": "ada"}));
        let account = json!({"username": "ada", "password": PASSPHRASE, "invitation": invited["code"]});
        let reader = session(&self.send("POST", "auth/enroll", "", &account).0);
        let key = json!({"secret": READER.secret});
        self.send("PUT", "me/credentials/library/kavita", &reader, &key);
        reader
    }

    fn a_book(&self, reader: &str) -> (String, Value) {
        self.until("the library is in", || {
            let books = self.json("GET", "books", reader, &Value::Null);
            books["books"].as_array().is_some_and(|books| !books.is_empty())
        });
        let books = self.json("GET", "books", reader, &Value::Null);
        let book = books["books"][0]["id"].as_str().unwrap().to_owned();
        let edition = self.json("POST", &format!("books/{book}/prepare"), reader, &Value::Null);
        let edition = edition["editionId"].as_str().unwrap();
        let manifest = self.json("GET", &format!("editions/{edition}/manifest"), reader, &Value::Null);
        let first = &manifest["blocks"][0];
        let block = format!("editions/{edition}/blocks/{}", first["id"].as_str().unwrap());
        let shown = self.json("GET", &block, reader, &Value::Null);
        let start = shown["text"].as_str().unwrap().find(PASSAGE).unwrap();
        let ada = self.json("GET", "me", reader, &Value::Null);
        let saving = format!(
            "{reader}\r\nif-none-match: *\r\nidempotency-key: read-past-the-lantern\r\nwordperch-reader: {}",
            ada["id"].as_str().unwrap()
        );
        let place = json!({"href": first["href"], "offset": start + 10 * PASSAGE.len()});
        self.send("PUT", &format!("editions/{edition}/progress"), &saving, &place);
        self.send("POST", &format!("books/{book}/read-to-place"), reader, &Value::Null);
        let note = json!({"id": NOTE, "href": first["href"], "start": start, "end": start + PASSAGE.len(),
            "quote": PASSAGE, "body": ""});
        (book, note)
    }

    fn choose(&self, reader: &str, choice: &Value) {
        let shown = self.json("GET", "me/intelligence", reader, &Value::Null);
        let mut settings = shown["settings"].clone();
        for (name, value) in choice.as_object().unwrap() {
            settings[name] = value.clone();
        }
        let change = json!({"revision": shown["revision"], "settings": settings});
        self.send("PATCH", "me/intelligence", reader, &change);
    }

    fn explained(&self, book: &str, reader: &str) -> Value {
        let ask = json!({"mode": "explain", "noteId": NOTE, "lens": "meaning"});
        let (_, lines) = self.send("POST", &format!("books/{book}/study"), reader, &ask);
        serde_json::from_str(lines.trim().lines().last().unwrap()).unwrap()
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test polls another process and has nothing to wait on"
)]
fn pause() {
    std::thread::sleep(Duration::from_millis(100));
}

fn session(head: &str) -> String {
    let cookies = head
        .lines()
        .filter_map(|line| line.split_once(": "))
        .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
        .filter_map(|(_, value)| value.split(';').next());
    cookies.collect::<Vec<_>>().join("; ")
}

fn program(root: &Path, port: u16, library: &FakeKavita, router: &Router) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
    command
        .current_dir(root)
        .env("PATH", root.join("bin"))
        .env("WORDPERCH_PODMAN", root.join("bin/podman"))
        .env("WORDPERCH_AGENT_HELPERS", root.join("helpers"))
        .env("WORDPERCH_AGENT_UPDATES", "manual")
        .env("WORDPERCH_STATE_DIR", root.join("state"))
        .env("WORDPERCH_ASSETS_DIR", root.join("assets"))
        .env("WORDPERCH_KEY_FILE", root.join("key"))
        .env("WORDPERCH_WEB_DIR", root.join("web"))
        .env("WORDPERCH_CONTENT_HELPER", root.join("content-helper"))
        .env("WORDPERCH_SHELF_DIR", KAVITA_PLUGINS)
        .env("WORDPERCH_PORT", port.to_string())
        .env("WORDPERCH_KAVITA_URL", library.base())
        .env("WORDPERCH_ALLOW_PRIVATE_HTTP", "true")
        .env("WORDPERCH_OPENROUTER_BASE", &router.base)
        .env("WORDPERCH_OPENROUTER_MODELS_URL", format!("{}/models", router.base))
        .env("WORDPERCH_NIGHTLY_BACKUPS", "off")
        .env("WORDPERCH_UPDATE_CHECK", "off")
        .env("WORDPERCH_OUTSIDE_SOURCES", "off")
        .env_remove("WORDPERCH_PUBLIC_ORIGIN")
        .env_remove("WORDPERCH_AI_PROVIDERS")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    command
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_key_added_on_a_new_server_explains_a_passage_with_its_source_and_a_receipt() {
    let server = Server::started().await;
    let owner = server.owner();
    let reader = server.reader(&owner);
    let nothing = server.json("GET", "me/ai", &reader, &Value::Null);
    assert_eq!(nothing["connections"], json!([]), "nobody may connect a key yet");

    let on = json!({"readerOpenCode": {"on": true, "freeModel": MODEL}});
    server.send("PUT", "admin/settings", &owner, &on);
    let offered = server.json("GET", "me/ai", &reader, &Value::Null);
    assert_eq!(offered["connections"][0]["provider"], "openrouter", "{offered}");

    let (book, note) = server.a_book(&reader);
    server.send("POST", &format!("books/{book}/notes"), &reader, &note);
    let unanswered = server.explained(&book, &reader);
    assert_eq!(unanswered["sources"][0]["quote"], PASSAGE, "{unanswered}");
    let by_a_model = |block: &Value| block["ai"] == true;
    assert!(
        !unanswered["blocks"].as_array().unwrap().iter().any(by_a_model),
        "{unanswered}"
    );

    let begun = server.json("POST", "me/ai/openrouter/sign-in", &reader, &json!({}));
    let flow = begun["flow"].as_str().unwrap();
    let code = json!({"code": router::good()});
    let connected = server.json("POST", &format!("me/ai/openrouter/sign-in/{flow}"), &reader, &code);
    assert_eq!(connected["state"], "connected", "{connected}");
    let choice = json!({"tasks": {"explain": ACCOUNT}, "openRouterFreeAcceptedAt": 1});
    server.choose(&reader, &choice);

    let page = server.explained(&book, &reader);
    assert_eq!(page["mode"], "explain", "{page}");
    assert_eq!(page["sources"][0]["quote"], PASSAGE, "{page}");
    let written = json!([{"kind": "Detail", "sources": [0], "text": EVIDENCE, "ai": true}]);
    assert_eq!(page["blocks"], written, "{page}");

    let receipts = server.json("GET", "me/intelligence/usage", &reader, &Value::Null);
    assert_eq!(receipts.as_array().map(Vec::len), Some(1), "{receipts}");
    let receipt = json!({"task": "explain", "model": MODEL, "destination": "openrouter", "state": "completed",
        "charge": "confirmed", "inputTokens": 120, "outputTokens": 30, "cost": 0});
    for (name, expected) in receipt.as_object().unwrap() {
        assert_eq!(&receipts[0][name], expected, "{name}: {receipts}");
    }
    let sandboxes = Value::from(server.engine.created()).to_string();
    assert!(
        !sandboxes.contains(&router::good()),
        "the key reached a sandbox's settings"
    );
}

async fn a_book_is_read_without(podman: Podman, reason: &str) {
    let server = Server::started_with(&podman).await;
    let owner = server.owner();
    let reader = server.reader(&owner);
    let (book, note) = server.a_book(&reader);
    server.send("POST", &format!("books/{book}/notes"), &reader, &note);

    let told = || server.json("GET", "admin/agent-runtime", &owner, &Value::Null);
    server.until("the server knows why", || {
        told()["unavailable"]
            .as_str()
            .is_some_and(|why| why.starts_with(reason))
    });
    let told = told();
    assert_eq!(told["engine"], Value::Null, "{told}");
    assert_eq!(server.engine.created(), Vec::<Value>::new(), "nothing was started");

    let books = server.json("GET", "books", &reader, &Value::Null);
    assert_eq!(books["books"][0]["id"], book, "{books}");
    let notes = server.json("GET", &format!("books/{book}/notes"), &reader, &Value::Null);
    assert!(notes.to_string().contains(NOTE), "{notes}");
    let explained = server.explained(&book, &reader);
    assert_eq!(explained["sources"][0]["quote"], PASSAGE, "{explained}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_book_is_read_before_podman_is_installed() {
    a_book_is_read_without(Podman::Missing, "Needs Podman on your server").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_book_is_read_when_podman_cannot_start() {
    let reason = "Podman couldn't start. The server needs a systemd user session";
    a_book_is_read_without(Podman::CannotStart, reason).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_book_is_read_while_podman_never_answers() {
    let reason = "AI programs run only in Podman on your server, and it isn't ready";
    a_book_is_read_without(Podman::NeverAnswers, reason).await;
}
