//! `wordperch relay` as its callers see it (M10, #270): Kotlin's errors and exit status, and the replies Kotlin's relay
//! wrote, byte for byte (recorded from the Kotlin distribution at 188f1375 in a network namespace with no route off
//! the machine). Wake-ups reach only the APNs stand-in (`wordperch_testkit::apns`), never Apple.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wordperch_testkit::apns::{Apple, key};

const SECRET: &str = "ssssssssssssssssssssssssssssssssssssssss";

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("relay-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The binary with only the `WORDPERCH_RELAY_*` settings given.
fn relay(settings: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wordperch"));
    command.arg("relay");
    for (name, _) in std::env::vars() {
        if name.starts_with("WORDPERCH_") && !name.starts_with("WORDPERCH_TEST") {
            command.env_remove(name);
        }
    }
    command.envs(settings.iter().copied());
    command
}

/// Exit status and standard error of a relay that stops at once.
fn fails(command: &mut Command) -> (Option<i32>, String) {
    let output = command.stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.stdout, b"");
    (output.status.code(), String::from_utf8(output.stderr).unwrap())
}

fn failure(message: &str) -> (Option<i32>, String) {
    (
        Some(1),
        format!("WordPerch could not start or run the command: {message}\n"),
    )
}

fn key_file() -> String {
    let file = folder().join("AuthKey_KEY123.p8");
    std::fs::write(&file, key().unwrap().pem).unwrap();
    file.display().to_string()
}

#[test]
fn settings_are_refused_with_kotlins_messages_in_its_order() {
    let file = key_file();
    let mut set = vec![("WORDPERCH_RELAY_APNS_KEY_FILE", file.as_str())];
    assert_eq!(
        fails(&mut relay(&[])),
        failure("Set WORDPERCH_RELAY_APNS_KEY_FILE for the relay.")
    );
    assert_eq!(
        fails(&mut relay(&[("WORDPERCH_RELAY_APNS_KEY_FILE", " ")])),
        failure("Set WORDPERCH_RELAY_APNS_KEY_FILE for the relay.")
    );
    assert_eq!(
        fails(&mut relay(&[(
            "WORDPERCH_RELAY_APNS_KEY_FILE",
            "/nonexistent/AuthKey.p8"
        )])),
        failure("/nonexistent/AuthKey.p8")
    );
    let folder = folder().display().to_string();
    assert_eq!(
        fails(&mut relay(&[("WORDPERCH_RELAY_APNS_KEY_FILE", &folder)])),
        failure("Is a directory")
    );
    assert_eq!(
        fails(&mut relay(&set)),
        failure("Set WORDPERCH_RELAY_APNS_KEY_ID for the relay.")
    );
    set.push(("WORDPERCH_RELAY_APNS_KEY_ID", "KEY123"));
    set.push(("WORDPERCH_RELAY_APNS_TEAM_ID", " "));
    assert_eq!(
        fails(&mut relay(&set)),
        failure("Set WORDPERCH_RELAY_APNS_TEAM_ID for the relay.")
    );
    set.pop();
    set.push(("WORDPERCH_RELAY_APNS_TEAM_ID", "TEAM456"));
    assert_eq!(
        fails(&mut relay(&set)),
        failure("Set WORDPERCH_RELAY_SECRET for the relay.")
    );
    let short = "x".repeat(31);
    set.push(("WORDPERCH_RELAY_SECRET", &short));
    assert_eq!(
        fails(&mut relay(&set)),
        failure("WORDPERCH_RELAY_SECRET must be at least 32 characters.")
    );
    set.pop();
    set.push(("WORDPERCH_RELAY_SECRET", SECRET));
    for (port, message) in [
        ("abc", "For input string: \"abc\""),
        (" 18786", "For input string: \" 18786\""),
        ("70000", "port out of range:70000"),
    ] {
        let mut with_port = set.clone();
        with_port.push(("WORDPERCH_RELAY_PORT", port));
        assert_eq!(fails(&mut relay(&with_port)), failure(message), "{port}");
    }
    let mut unresolved = set.clone();
    unresolved.push(("WORDPERCH_RELAY_BIND_ADDRESS", "no.such.host.invalid"));
    assert_eq!(fails(&mut relay(&unresolved)), failure("null"));
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    set.push(("WORDPERCH_RELAY_PORT", &port));
    assert_eq!(fails(&mut relay(&set)), failure("Address already in use"));
}

/// Only `relay` alone is the relay; any longer command line gets Kotlin's usage (slice S2a).
#[test]
fn only_relay_alone_runs_here() {
    let (status, stderr) = fails(relay(&[]).arg("now"));
    assert_eq!(status, Some(1));
    assert!(
        stderr.contains("WordPerch could not start or run the command: Usage: wordperch [relay|"),
        "{stderr}"
    );
}

/// A running relay, killed when dropped.
struct Running(Child, u16);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(apple: &Apple) -> Running {
    let file = key_file();
    let free = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let base = apple.base();
    let port_text = port.to_string();
    let child = relay(&[
        ("WORDPERCH_RELAY_APNS_KEY_FILE", &file),
        ("WORDPERCH_RELAY_APNS_KEY_ID", "KEY123"),
        ("WORDPERCH_RELAY_APNS_TEAM_ID", "TEAM456"),
        ("WORDPERCH_RELAY_SECRET", SECRET),
        ("WORDPERCH_RELAY_PORT", &port_text),
        ("WORDPERCH_RELAY_APNS_BASE", &base),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .unwrap();
    let mut running = Running(child, port);
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(running.0.try_wait().unwrap().is_none(), "the relay stopped");
        assert!(Instant::now() < deadline, "the relay never listened");
        std::thread::sleep(Duration::from_millis(50));
    }
    running
}

/// Sends `request` as it is and reads the reply until the relay closes the connection.
fn exchange(port: u16, request: &[u8]) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    stream.write_all(request).unwrap();
    let mut reply = Vec::new();
    let _ = stream.read_to_end(&mut reply);
    String::from_utf8_lossy(&reply).into_owned()
}

fn post(port: u16, auth: Option<&str>, body: &str) -> String {
    let auth = auth.map_or_else(String::new, |a| format!("Authorization: {a}\r\n"));
    exchange(
        port,
        format!(
            "POST /v1/wake HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n{auth}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .as_bytes(),
    )
}

fn empty(status: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
}

#[test]
fn replies_are_kotlins_byte_for_byte() {
    let apple = Apple::start().unwrap();
    let relay = start(&apple);
    let port = relay.1;
    let bearer = format!("Bearer {SECRET}");
    let token = format!(r#"{{"token":"{}"}}"#, "ab".repeat(32));
    assert_eq!(post(port, None, &token), empty("401 Unauthorized"));
    assert_eq!(
        post(port, Some(&format!("Bearer {}", "w".repeat(40))), &token),
        empty("401 Unauthorized")
    );
    assert_eq!(
        post(port, Some(&format!("bearer {SECRET}")), &token),
        empty("401 Unauthorized")
    );
    for body in [
        r#"{"token":"not-a-token"}"#,
        "not json",
        "[]",
        r#"{"token":null}"#,
        "",
        r#"{"token":123}"#,
    ] {
        assert_eq!(post(port, Some(&bearer), body), empty("400 Bad Request"), "{body}");
    }
    for (body, class) in [
        (r#"{"token":{}}"#, "JsonObject"),
        (r#"{"token":"x","collapse":[]}"#, "JsonArray"),
    ] {
        let text = format!("Element class kotlinx.serialization.json.{class} is not a JsonPrimitive");
        assert_eq!(
            post(port, Some(&bearer), body),
            format!(
                "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\nContent-Type: text/plain; charset=UTF-8\r\n\
                 Connection: close\r\n\r\n{text}",
                text.len()
            )
        );
    }
    let get = |method: &str, path: &str| {
        exchange(
            port,
            format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes(),
        )
    };
    for method in ["GET", "OPTIONS", "PUT", "DELETE"] {
        assert_eq!(get(method, "/v1/wake"), empty("405 Method Not Allowed"), "{method}");
    }
    assert_eq!(
        get("HEAD", "/v1/wake"),
        "HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n"
    );
    for path in ["/", "/v1/other", "/V1/wake", "/v1/wake/"] {
        assert_eq!(get("GET", path), empty("404 Not Found"), "{path}");
    }
    assert_eq!(
        exchange(port, b"POST /v1/wake HTTP/1.0\r\nContent-Length: 0\r\n\r\n"),
        "HTTP/1.0 401 Unauthorized\r\nContent-Length: 0\r\n\r\n"
    );
    assert_eq!(
        get("HEAD", "/nope"),
        "HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n"
    );
    assert_eq!(get("GET", "/v1/w%61ke"), empty("405 Method Not Allowed"));
    // A connection kept open gets no `Connection` header.
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .write_all(b"POST /v1/wake HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n")
        .unwrap();
    let expected = b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n";
    let mut reply = vec![0; expected.len()];
    stream.read_exact(&mut reply).unwrap();
    assert_eq!(String::from_utf8_lossy(&reply), String::from_utf8_lossy(expected));
    assert!(apple.seen().is_empty(), "nothing reached APNs");
}

#[test]
fn wake_ups_reach_apns_over_http2() {
    let apple = Apple::start().unwrap();
    let relay = start(&apple);
    let bearer = format!("Bearer {SECRET}");
    let device = "ab".repeat(32);
    let wake = |body: String| post(relay.1, Some(&bearer), &body);
    assert_eq!(
        wake(format!(r#"{{"token":"{device}","collapse":"c"}}"#)),
        empty("202 Accepted")
    );
    apple.reply(410, "");
    assert_eq!(wake(format!(r#"{{"token":"{device}"}}"#)), empty("410 Gone"));
    apple.reply(400, r#"{"reason":"BadDeviceToken"}"#);
    assert_eq!(wake(format!(r#"{{"token":"{device}"}}"#)), empty("410 Gone"));
    apple.reply(503, "");
    assert_eq!(wake(format!(r#"{{"token":"{device}"}}"#)), empty("502 Bad Gateway"));
    // kotlinx keeps a number as written, and the body is cut at 2,000 characters before it is read.
    let digits = "1".repeat(64);
    assert_eq!(wake(format!(r#"{{"token":{digits}}}"#)), empty("202 Accepted"));
    let padded = format!(r#"{{"token":"{device}"}}{}garbage"#, " ".repeat(2_000));
    assert_eq!(wake(padded), empty("202 Accepted"));
    let long = format!(r#"{{"token":"{device}","pad":"{}"}}"#, "x".repeat(2_000));
    assert_eq!(wake(long), empty("400 Bad Request"));
    let seen = apple.seen();
    assert_eq!(seen.len(), 6);
    assert!(seen.iter().all(|s| s.version == "HTTP/2.0" && s.method == "POST"));
    assert_eq!(seen[0].path, format!("/3/device/{device}"));
    assert_eq!(seen[0].header("apns-collapse-id"), Some("c"));
    assert_eq!(seen[1].header("apns-collapse-id"), Some("wordperch"));
    assert_eq!(seen[4].path, format!("/3/device/{digits}"));
}
