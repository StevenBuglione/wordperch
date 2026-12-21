#![expect(clippy::expect_used, reason = "tests fail by panicking")]

mod common;

use std::sync::{Arc, Mutex};

use common::{Lab, ann, fixture, get};
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message as Frame;
use wordperch_contract::types::PluginStatus;
use wordperch_plugins::{HostError, Running, SERVICE_ADDRESS, SERVICE_KEY};

const LAB: &str = "fixture.service";
const KEY: &str = "synthetic-owner-key";

#[derive(Debug)]
struct Origin {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

async fn serve(mut stream: TcpStream, asked: Arc<Mutex<Vec<String>>>) {
    let mut first = [0_u8; 2048];
    let count = stream.peek(&mut first).await.expect("a request");
    let head = String::from_utf8_lossy(first.get(..count).unwrap_or_default()).into_owned();
    asked.lock().expect("the list").push(head.clone());
    if head.starts_with("GET /base/live ") {
        let mut socket = tokio_tungstenite::accept_async(stream).await.expect("a handshake");
        while let Some(Ok(frame)) = socket.next().await
            && frame != Frame::text("bye")
        {
            socket.send(frame).await.expect("echoed");
        }
        drop(socket.close(None).await);
        return;
    }
    let taken = stream.read(&mut first).await.expect("the request");
    assert_eq!(taken, count);
    let reply = if head.contains("/v1/moved ") {
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    } else if head.contains("/v1/refused ") {
        "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    } else if head.contains("/v1/open ") {
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n"
    } else {
        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello"
    };
    stream.write_all(reply.as_bytes()).await.expect("answered");
    drop(stream.read(&mut first).await);
}

async fn origin() -> Origin {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}/base", listener.local_addr().expect("an address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    drop(tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            drop(tokio::spawn(serve(stream, Arc::clone(&seen))));
        }
    }));
    Origin { address, asked }
}

fn set(key: &str, value: &str) -> (String, String) {
    (key.to_owned(), value.to_owned())
}

async fn running(lab: &Lab, address: &str) -> Arc<Running> {
    lab.host.install(fixture("service-lab")).await.expect("installed");
    let info = lab
        .host
        .approve(LAB, &["network:service".to_owned()])
        .await
        .expect("approved");
    assert_eq!(info.status, PluginStatus::NeedsSettings);
    assert_eq!(
        info.problem.as_deref(),
        Some("Set Lab service address, Lab service key first.")
    );
    let info = lab
        .host
        .configure(LAB, &[set(SERVICE_ADDRESS, address), set(SERVICE_KEY, KEY)])
        .await
        .expect("configured");
    assert_eq!((info.status, info.problem), (PluginStatus::Active, None));
    lab.host.plugin(LAB).expect("running")
}

async fn fetch(running: &Running, path: &str) -> String {
    get(running, &ann(), "fetch", &[], &[("path", path)])
        .await
        .expect("an answer")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_reaches_only_the_paths_it_declared_at_the_owners_address() {
    let origin = origin().await;
    let lab = Lab::new(|_| {});
    let running = running(&lab, &origin.address).await;
    assert_eq!(fetch(&running, "v1/greeting").await, r#"200 "200 hello""#);
    for path in [
        "admin",
        "v1/../admin",
        "//127.0.0.1:1/v1/",
        "v1/%2e%2e/admin",
        "http://127.0.0.1:1/v1/",
    ] {
        let refused = fetch(&running, path).await;
        assert!(refused.contains("refused: "), "{path}: {refused}");
    }
    assert!(fetch(&running, "v1/moved").await.contains("redirected"));
    assert!(fetch(&running, "v1/refused").await.contains("key rejected"));
    let asked = origin.asked.lock().expect("the list").clone();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked.iter().all(|head| head.starts_with("GET /base/v1/")), "{asked:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owners_permission_for_the_service_opens_no_other_address() {
    let origin = origin().await;
    let lab = Lab::new(|_| {});
    let running = running(&lab, &origin.address).await;
    let refused = get(&running, &ann(), "around", &[], &[]).await;
    assert!(refused.is_err(), "{refused:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_holds_a_live_session_and_a_bounded_number_of_connections() {
    let origin = origin().await;
    let lab = Lab::new(|_| {});
    let running = running(&lab, &origin.address).await;
    let talked = get(&running, &ann(), "talk", &[], &[]).await.expect("an answer");
    assert!(talked.contains("hello") && talked.contains("Timeout"), "{talked}");
    assert_eq!(
        get(&running, &ann(), "crowd", &[], &[]).await.expect("a count"),
        "200 8"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owners_key_reaches_the_service_and_nobody_else() {
    let origin = origin().await;
    let lab = Lab::new(|_| {});
    let running = running(&lab, &origin.address).await;
    fetch(&running, "v1/greeting").await;
    fetch(&running, "v1/refused").await;
    let asked = origin.asked.lock().expect("the list").join("\n").to_lowercase();
    assert!(asked.contains(&format!("x-api-key: {KEY}")), "{asked}");
    let seen = get(&running, &ann(), "settings", &[], &[]).await.expect("settings");
    assert_eq!(seen, "200 [null,null,null]");
    let info = lab.host.info(LAB).expect("listed").expect("the plugin");
    let shown = format!("{info:?} {:?} {:?}", lab.logged(), running);
    assert!(!shown.contains(KEY), "{shown}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_address_takes_effect_at_once_and_never_gets_the_old_key() {
    let (first, second) = (origin().await, origin().await);
    let lab = Lab::new(|_| {});
    let running = running(&lab, &first.address).await;
    fetch(&running, "v1/greeting").await;
    let refused = lab.host.configure(LAB, &[set(SERVICE_ADDRESS, &second.address)]).await;
    assert!(
        matches!(&refused, Err(HostError::Invalid(reason)) if reason.contains("key again")),
        "{refused:?}"
    );
    for wrong in ["ftp://home.example", "http://user:pass@home.example", "not an address"] {
        let refused = lab
            .host
            .configure(LAB, &[set(SERVICE_ADDRESS, wrong), set(SERVICE_KEY, KEY)])
            .await;
        assert!(matches!(refused, Err(HostError::Invalid(_))), "{wrong}: {refused:?}");
    }
    lab.host
        .configure(
            LAB,
            &[set(SERVICE_ADDRESS, &second.address), set(SERVICE_KEY, "another-key")],
        )
        .await
        .expect("configured");
    let running = lab.host.plugin(LAB).expect("running again");
    fetch(&running, "v1/greeting").await;
    assert_eq!(first.asked.lock().expect("the list").len(), 1);
    let asked = second.asked.lock().expect("the list").join("\n");
    assert!(asked.contains("another-key") && !asked.contains(KEY), "{asked}");
}
