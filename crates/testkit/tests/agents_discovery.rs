use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use wordperch_agents::discovery::{EngineSocket, EngineStatus, NONE, NOT_RUNNING, current_uid, detect, supported};
use wordperch_agents::host::Env;
use wordperch_agents::image_rules::{self, ImageRules};
use wordperch_agents::service::{Engines, NO_SESSION};
use wordperch_testkit::engine::FakeEngine;

fn reason(status: EngineStatus) -> String {
    match status {
        EngineStatus::Ready { facts, .. } => format!("ready: {facts:?}"),
        EngineStatus::Unavailable(reason) => reason,
    }
}

#[tokio::test]
async fn only_a_rootless_podman_of_the_servers_own_user_is_used() {
    let dir = tempfile::tempdir().unwrap();
    let uid = current_uid();
    let places = [EngineSocket::private(&dir.path().join("podman/podman.sock"))];
    assert_eq!(reason(detect(&places, uid).await), NONE);
    let _engine = FakeEngine::start(dir.path()).unwrap();
    let EngineStatus::Ready { facts, .. } = detect(&places, uid).await else {
        panic!("no engine");
    };
    assert!(facts.rootless && !facts.virtual_machine);
    assert_eq!(
        (facts.architecture.as_str(), facts.api_version.as_str()),
        ("amd64", "1.41")
    );
    assert_eq!(reason(detect(&places, uid.map(|u| u + 1)).await), NONE);
}

#[tokio::test]
async fn an_older_podman_is_refused_with_the_version_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let engine = FakeEngine::listen(dir.path().join("old.sock"), "4.3.1").unwrap();
    let status = Engines::at(vec![EngineSocket::private(engine.socket())]).detect().await;
    assert_eq!(reason(status), "Podman 4.3.1 is too old. WordPerch needs 4.9 or newer");
    assert!(supported("4.9.3") && supported("6.1.4") && supported("5.0.0-rc1") && supported("10.0.0"));
    assert!(!supported("4.8.3") && !supported("") && !supported("five.0"));
}

#[test]
fn the_command_doctor_gives_writes_rules_podman_can_use() {
    let home = tempfile::tempdir().unwrap();
    let own = home.path().join(".config/containers/policy.json");
    let places = [own.clone()];
    assert_eq!(image_rules::look(&places), ImageRules::Missing);
    let done = std::process::Command::new("sh")
        .args(["-c", image_rules::WRITE])
        .env("HOME", home.path())
        .status()
        .unwrap();
    assert!(done.success());
    assert_eq!(image_rules::look(&places), ImageRules::Present(own));
}

#[tokio::test]
async fn docker_is_never_an_engine() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("docker.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            drop(stream.read(&mut [0; 1024]));
            let body = r#"{"Version":"28.0.0","ApiVersion":"1.41","Arch":"amd64","Components":[{"Name":"Engine"}]}"#;
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            drop(stream.write_all(format!("{head}{body}").as_bytes()));
        }
    });
    let status = Engines::at(vec![EngineSocket::private(&socket)]).detect().await;
    assert_eq!(reason(status), NOT_RUNNING);
}

fn command(dir: &Path, name: &str, script: &str) -> std::io::Result<PathBuf> {
    let file = dir.join(name);
    std::fs::write(&file, format!("#!/bin/sh\n{script}\n"))?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))?;
    Ok(file)
}

fn env(dir: &Path) -> Env {
    let dir = dir.display().to_string();
    Arc::new(move |name| matches!(name, "PATH" | "XDG_RUNTIME_DIR").then(|| dir.clone()))
}

fn listens(calls: &Path) -> std::io::Result<Vec<PathBuf>> {
    Ok(std::fs::read_to_string(calls)?
        .split_whitespace()
        .filter_map(|word| word.strip_prefix("--socket-property=ListenStream="))
        .map(PathBuf::from)
        .collect())
}

#[tokio::test]
async fn a_service_still_stopping_cannot_take_the_next_ones_socket() {
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    for name in ["podman", "systemctl", "systemd-run"] {
        command(dir.path(), name, &format!("echo {name} \"$@\" >> {}", calls.display())).unwrap();
    }
    let _first = Engines::system(&env(dir.path()), "home").await;
    let _second = Engines::system(&env(dir.path()), "home").await;
    let sockets = listens(&calls).unwrap();
    assert_eq!(sockets.len(), 2);
    assert_ne!(sockets[0], sockets[1]);
}

#[tokio::test]
async fn the_server_starts_and_stops_its_own_podman_service() {
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    let note = |name: &str| format!("echo {name} \"$@\" >> {}", calls.display());
    assert_eq!(
        reason(Engines::system(&env(dir.path()), "home").await.detect().await),
        NONE
    );
    let podman = command(dir.path(), "podman", "exit 1").unwrap();
    assert_eq!(
        reason(Engines::system(&env(dir.path()), "home").await.detect().await),
        NO_SESSION
    );
    command(dir.path(), "systemctl", &note("systemctl")).unwrap();
    command(dir.path(), "systemd-run", "echo no user session >&2; exit 1").unwrap();
    assert_eq!(
        reason(Engines::system(&env(dir.path()), "home").await.detect().await),
        NO_SESSION
    );

    command(dir.path(), "systemd-run", &note("systemd-run")).unwrap();
    std::fs::remove_file(&calls).unwrap();
    let unit = format!("wordperch-podman-{}", &wordperch_agents::sha256(b"home")[..12]);
    let engines = Engines::system(&env(dir.path()), "home").await;
    let socket = listens(&calls).unwrap().pop().unwrap();
    assert_eq!(socket.parent(), Some(dir.path().join(&unit).as_path()));
    let engine = FakeEngine::listen(socket.clone(), "5.4.0").unwrap();
    assert!(matches!(engines.detect().await, EngineStatus::Ready { .. }));
    assert_eq!(engine.socket(), socket);
    engines.stop().await;
    let stop = format!("systemctl --user --quiet stop {unit}-*.socket {unit}-*.service");
    let said = std::fs::read_to_string(&calls).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!((lines.len(), lines[0], lines[2]), (3, stop.as_str(), stop.as_str()));
    assert!(
        lines[1].contains(&format!("ListenStream={}", socket.display())),
        "{said}"
    );
    assert!(
        lines[1].contains("SocketMode=0600") && lines[1].contains("DirectoryMode=0700"),
        "{said}"
    );
    assert!(
        lines[1].ends_with(&format!("{} system service --time=60", podman.display())),
        "{said}"
    );
}

#[tokio::test]
async fn a_podman_service_that_was_never_closed_is_still_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    for name in ["podman", "systemctl", "systemd-run"] {
        command(dir.path(), name, &format!("echo {name} \"$@\" >> {}", calls.display())).unwrap();
    }
    drop(Engines::system(&env(dir.path()), "home").await);
    let unit = format!("wordperch-podman-{}", &wordperch_agents::sha256(b"home")[..12]);
    let stop = format!("systemctl --user --quiet --no-block stop {unit}-*.socket {unit}-*.service");
    let stopped = async {
        while !std::fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .any(|line| line == stop)
        {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), stopped)
        .await
        .unwrap();
}
