#![cfg(test)]

use workspace_hack as _;

use std::fs;
use std::io::{BufRead as _, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_address_api::program::{PROTOCOL, Report, Said, Told};
use wordperch_address_api::visitor::Visitor;
use wordperch_address_api::{Phase, Reach, Trouble};
use wordperch_manager::{Host as _, System};

const PATIENCE: Duration = Duration::from_secs(60);
const ORIGIN: &str = "https://shelf-k4mq.tail1234.ts.net";
const HOST: &str = "shelf-k4mq.tail1234.ts.net";
const OWN: &str = "https://books.example.com";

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
        if std::thread::panicking() {
            eprintln!(
                "{}",
                fs::read_to_string(self.folder.path().join("log")).unwrap_or_default()
            );
        }
    }
}

struct Program {
    from: BufReader<UnixStream>,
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

fn command(root: &Path, port: u16, settings: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("WORDPERCH_")) {
        command.env_remove(name);
    }
    command
        .current_dir(root)
        .env("WORDPERCH_STATE_DIR", root.join("state"))
        .env("WORDPERCH_ASSETS_DIR", root.join("assets"))
        .env("WORDPERCH_KEY_FILE", root.join("key"))
        .env("WORDPERCH_WEB_DIR", root.join("web"))
        .env("WORDPERCH_ADDRESS_DIR", root.join("address"))
        .env("WORDPERCH_PORT", port.to_string())
        .env("WORDPERCH_NIGHTLY_BACKUPS", "off")
        .env("WORDPERCH_UPDATE_CHECK", "off")
        .envs(settings.iter().copied());
    command
}

#[expect(clippy::disallowed_methods, reason = "a test's own thread waits for the server")]
fn pause() {
    std::thread::sleep(Duration::from_millis(25));
}

fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let begun = Instant::now();
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(begun.elapsed() < PATIENCE, "waited too long: {what}");
        pause();
    }
}

fn exchange(mut socket: impl Read + Write, request: &str) -> Option<(u16, String, Value)> {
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

fn request(host: &str, origin: &str, cookie: &str, method: &str, path: &str, body: &str) -> String {
    format!(
        "{method} /api/v2/{path} HTTP/1.1\r\nhost: {host}\r\norigin: {origin}\r\ncookie: {cookie}\r\n\
         content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

impl Server {
    fn with(settings: &[(&str, &str)]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let port = wordperch_testkit::port::unclaimed();
        web(&root.join("web"));
        let ran = |verb| command(root, port, settings).args(["admin", verb]).output().unwrap();
        assert!(ran("init-key").status.success());
        let code = String::from_utf8(ran("claim").stdout).unwrap().trim().to_owned();
        let log = fs::File::create(root.join("log")).unwrap();
        let process = command(root, port, settings)
            .stdout(log.try_clone().unwrap())
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap();
        let mut server = Self {
            folder,
            port,
            owner: String::new(),
            process,
        };
        until("the server answers", || server.ask("GET", "setup/status", ""));
        let claim = json!({"code": code, "name": "Owner"}).to_string();
        let (status, head, _) = server.ask("POST", "setup/claim", &claim).unwrap();
        assert_eq!(status, 201);
        let (_, cookie) = head.split_once("wordperch-owner=").unwrap();
        server.owner = format!("wordperch-owner={}", cookie.split(';').next().unwrap());
        server
    }

    fn ask(&self, method: &str, path: &str, body: &str) -> Option<(u16, String, Value)> {
        let socket = TcpStream::connect(("127.0.0.1", self.port)).ok()?;
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let host = format!("127.0.0.1:{}", self.port);
        let origin = format!("http://{host}");
        exchange(socket, &request(&host, &origin, &self.owner, method, path, body))
    }

    fn address(&self) -> Option<Value> {
        self.ask("GET", "admin/server-address", "")
            .filter(|(status, ..)| *status == 200)
            .map(|(.., address)| address)
    }

    fn choose(&self, reach: Option<&str>) -> (u16, Value) {
        let body = json!({"reach": reach}).to_string();
        let (status, _, body) = self.ask("PUT", "admin/server-address", &body).unwrap();
        (status, body)
    }

    fn in_phase(&self, phase: &str) -> Value {
        until(phase, || self.address().filter(|address| address["phase"] == phase))
    }

    fn socket(&self, name: &str) -> PathBuf {
        self.folder.path().join("address").join(name)
    }

    fn visits(&self, method: &str, path: &str) -> Option<(u16, String, Value)> {
        let mut socket = UnixStream::connect(self.socket("visitors.sock")).ok()?;
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let visitor = serde_json::to_vec(&Visitor::Internet).unwrap();
        let length = u16::try_from(visitor.len()).unwrap().to_be_bytes();
        socket.write_all(&length).ok()?;
        socket.write_all(&visitor).ok()?;
        exchange(socket, &request(HOST, ORIGIN, &self.owner, method, path, ""))
    }
}

impl Program {
    fn starts(server: &Server) -> (Self, Told) {
        let socket = until("the program's socket", || {
            UnixStream::connect(server.socket("program.sock")).ok()
        });
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let mut program = Self {
            from: BufReader::new(socket),
        };
        program.says(&Said::Hello { protocol: PROTOCOL });
        let mut line = String::new();
        program.from.read_line(&mut line).unwrap();
        let told = serde_json::from_str(&line).unwrap();
        (program, told)
    }

    fn says(&mut self, said: &Said) {
        let line = serde_json::to_string(said).unwrap() + "\n";
        self.from.get_mut().write_all(line.as_bytes()).unwrap();
    }

    fn reports(&mut self, phase: Phase) {
        self.says(&Said::Now(Report {
            phase,
            link: phase
                .waits_for_person()
                .then(|| "https://login.tailscale.com/a/1b2c".to_owned()),
            origin: (phase == Phase::Ready).then(|| ORIGIN.to_owned()),
            trouble: (phase == Phase::Trouble).then_some(Trouble::ServiceUnreachable),
            signed_in_until: None,
        }));
    }
}

#[test]
fn the_owner_turns_the_address_on_and_the_server_answers_there() {
    let server = Server::with(&[]);
    let before = server.address().unwrap();
    assert_eq!((&before["available"], &before["phase"]), (&json!(true), &json!("off")));
    let (status, begun) = server.choose(Some("private"));
    assert_eq!((status, &begun["phase"]), (200, &json!("starting")));

    let (mut program, told) = Program::starts(&server);
    assert!(matches!(
        told,
        Told::Work {
            reach: Reach::Private,
            ..
        }
    ));
    program.reports(Phase::SignIn);
    let waiting = server.in_phase("signIn");
    assert_eq!(waiting["link"], "https://login.tailscale.com/a/1b2c");
    program.reports(Phase::Trouble);
    let trouble = server.in_phase("trouble");
    assert_eq!(trouble["problem"]["code"], "tailscale_unreachable");
    program.reports(Phase::Ready);

    let visited = until("the new address answers", || {
        server
            .visits("POST", "admin/jobs/backup")
            .filter(|(status, ..)| *status != 403)
    });
    assert_eq!(visited.0, 200, "{}", visited.1);
    let (_again, told) = Program::starts(&server);
    assert!(matches!(told, Told::Work { .. }));
    assert_eq!(server.address().unwrap()["origin"], ORIGIN);

    let (status, off) = server.choose(None);
    assert_eq!((status, &off["phase"]), (200, &json!("off")));
    until("the old address is refused", || {
        server
            .visits("POST", "admin/jobs/backup")
            .filter(|(status, ..)| *status == 403)
    });
    assert!(server.address().is_some(), "the server still answers on this computer");
}

#[test]
fn the_setup_command_asks_and_chooses_through_the_private_socket() {
    let server = Server::with(&[]);
    let folder = server.folder.path().join("address");
    let asks = |said: &Said| match System.about_address(&folder, said).unwrap() {
        Told::Status(status) => status,
        other @ (Told::Work { .. } | Told::Kept { .. } | Told::Stop { .. } | Told::Refused(_)) => {
            panic!("not a status: {other:?}")
        }
    };
    assert_eq!(asks(&Said::Status).phase, Phase::Off);
    let private = Said::Turn {
        reach: Some(Reach::Private),
    };
    assert_eq!(asks(&private).reach, Some(Reach::Private));
    let (mut program, _) = Program::starts(&server);
    program.reports(Phase::SignIn);
    let waiting = until("the sign-in link", || {
        Some(asks(&Said::Status)).filter(|status| status.link.is_some())
    });
    assert_eq!(waiting.phase, Phase::SignIn);
    program.reports(Phase::Trouble);
    until("the trouble", || asks(&Said::Status).trouble);
    let again = asks(&private);
    assert_eq!(
        (again.phase, again.trouble),
        (Phase::Starting, None),
        "an old trouble isn't told twice"
    );
    assert_eq!(asks(&Said::Turn { reach: None }).phase, Phase::Off);

    let own = Server::with(&[("WORDPERCH_PUBLIC_ORIGIN", OWN)]);
    let refused = System.about_address(&own.folder.path().join("address"), &private);
    assert!(matches!(
        refused,
        Ok(Told::Refused(wordperch_address_api::Refusal::AddressExists))
    ));
}

#[test]
fn an_address_someone_set_up_is_never_replaced() {
    let server = Server::with(&[("WORDPERCH_PUBLIC_ORIGIN", OWN)]);
    assert_eq!(server.address().unwrap()["ownAddress"], OWN);
    for reach in ["private", "public"] {
        let (status, refused) = server.choose(Some(reach));
        assert_eq!((status, &refused["code"]), (409, &json!("address_exists")), "{refused}");
    }
    assert!(!server.socket("wanted").exists() && !server.socket("address.json").exists());
}

#[test]
fn a_program_that_dies_leaves_the_server_working() {
    let mut server = Server::with(&[]);
    server.choose(Some("private"));
    let (mut program, _) = Program::starts(&server);
    program.reports(Phase::Certificate);
    server.in_phase("certificate");
    drop(program);
    let address = server.in_phase("starting");
    assert_eq!(address["reach"], "private");
    server.owner.clear();
    let stranger = |path| server.ask("GET", path, "").unwrap().0;
    assert_eq!(stranger("admin/server-address"), stranger("admin/server-update"));
    assert!([401, 403].contains(&stranger("admin/server-address")));
}
