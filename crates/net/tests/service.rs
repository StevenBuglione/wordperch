#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message as Frame;
use wordperch_net::service::{Entered, KeyHeader, Message, Request, Service, ServiceError};

const KEY: &str = "synthetic-key-0001";

async fn listener() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    (listener, address)
}

async fn head(stream: &mut TcpStream) -> String {
    let mut read = Vec::new();
    let mut byte = [0_u8; 1];
    while !read.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).await.expect("a request") == 0 {
            break;
        }
        read.extend(byte);
    }
    String::from_utf8(read).expect("text").to_lowercase()
}

fn entered(address: &str) -> Service {
    Service::new(&Entered {
        address,
        key: Some(KEY),
        ..Entered::default()
    })
    .expect("a service")
}

fn get(path: &str) -> Request<'_> {
    Request {
        method: "GET",
        path,
        ..Request::default()
    }
}

async fn answering(reply: &'static str) -> (Service, tokio::task::JoinHandle<String>) {
    let (listener, address) = listener().await;
    let served = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let asked = head(&mut stream).await;
        stream.write_all(reply.as_bytes()).await.expect("sent");
        asked
    });
    (entered(&format!("{address}/base")), served)
}

#[tokio::test]
async fn an_answer_arrives_in_parts_before_the_service_has_finished() {
    let (listener, address) = listener().await;
    let (read, may_finish) = oneshot::channel::<()>();
    let served = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let asked = head(&mut stream).await;
        let start = "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nfirst\r\n";
        stream.write_all(start.as_bytes()).await.expect("sent");
        may_finish.await.expect("the first part was read");
        stream.write_all(b"4\r\nlast\r\n0\r\n\r\n").await.expect("sent");
        asked
    });
    let mut answer = entered(&address).send(get("v1/speech?x=1")).await.expect("an answer");
    assert_eq!((answer.status(), answer.content_type()), (200, Some("audio/mpeg")));
    assert_eq!(answer.read().await, Ok(Some(b"first".to_vec())));
    read.send(()).expect("still serving");
    assert_eq!(answer.read().await, Ok(Some(b"last".to_vec())));
    assert_eq!(answer.read().await, Ok(None));
    let asked = served.await.expect("served");
    assert!(asked.starts_with("get /v1/speech?x=1 "), "{asked}");
    assert!(asked.contains(&format!("authorization: bearer {KEY}")), "{asked}");
}

#[tokio::test]
async fn a_redirect_is_never_followed() {
    let (elsewhere, other) = listener().await;
    let (origin, address) = listener().await;
    let served = tokio::spawn(async move {
        let (mut stream, _) = origin.accept().await.expect("a connection");
        head(&mut stream).await;
        let reply = format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {other}/\r\nContent-Length: 0\r\n\r\n");
        stream.write_all(reply.as_bytes()).await.expect("sent");
    });
    let refused = entered(&address)
        .send(get("v1/models"))
        .await
        .expect_err("not followed");
    assert!(
        matches!(&refused, ServiceError::Failed(reason) if reason.contains("redirected")),
        "{refused}"
    );
    served.await.expect("served");
    let contacted = tokio::time::timeout(Duration::from_millis(200), elsewhere.accept()).await;
    assert!(contacted.is_err(), "the redirect's target was contacted");
}

#[tokio::test]
async fn paths_stay_inside_the_owners_address() {
    let service = entered("http://127.0.0.1:9/base");
    for path in [
        "/v1",
        "//other.example/x",
        "https://other.example/x",
        "http://127.0.0.1:10/base/x",
        "../x",
        "a/../../x",
        "a/%2e%2e/x",
        "a%2Fb",
        "a\\b",
        "a#b",
        "a\r\nb",
        "javascript:x",
    ] {
        let refused = service.send(get(path)).await.expect_err(path);
        assert!(matches!(refused, ServiceError::Refused(_)), "{path}: {refused}");
        let refused = service.connect(path).await.expect_err(path);
        assert!(matches!(refused, ServiceError::Refused(_)), "{path}: {refused}");
    }
}

#[tokio::test]
async fn a_path_may_carry_an_address_in_its_query() {
    let (service, served) = answering("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
    let answer = service
        .send(get("read?from=https://a.example/../b"))
        .await
        .expect("an answer");
    assert_eq!(answer.text(10).await, Ok("ok".to_owned()));
    let asked = served.await.expect("served");
    assert!(
        asked.starts_with("get /base/read?from=https://a.example/../b "),
        "{asked}"
    );
}

#[tokio::test]
async fn a_refused_key_and_a_long_answer_are_named() {
    let (service, _served) = answering("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n").await;
    assert_eq!(service.send(get("x")).await.map(drop), Err(ServiceError::KeyRejected));
    let (service, _served) = answering("HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nlonger").await;
    let answer = service.send(get("x")).await.expect("an answer");
    assert!(matches!(answer.text(3).await, Err(ServiceError::Failed(_))));
}

#[test]
fn an_unsafe_address_is_refused_when_the_owner_enters_it() {
    for address in [
        "",
        "speech.example.com",
        "ftp://speech.example.com",
        "https://name:secret@speech.example.com",
        "https://speech.example.com/?key=1",
        "https://speech.example.com/#x",
        "http://8.8.8.8",
    ] {
        let entered = Entered {
            address,
            ..Entered::default()
        };
        assert!(
            matches!(Service::new(&entered), Err(ServiceError::Refused(_))),
            "{address}"
        );
    }
    for address in [
        "https://speech.example.com/v1/",
        "http://192.168.1.20:8880",
        "http://[fd12::1]:8880",
    ] {
        let entered = Entered {
            address,
            ..Entered::default()
        };
        assert!(Service::new(&entered).is_ok(), "{address}");
    }
}

#[tokio::test]
async fn the_key_never_shows_in_debug_output_or_errors() {
    let settings = Entered {
        address: "http://127.0.0.1:9",
        key: Some(KEY),
        header: KeyHeader::ApiKey,
        ca: None,
    };
    let service = Service::new(&settings).expect("a service");
    let failed = service.send(get("x")).await.expect_err("nothing listens there");
    let shown = format!("{settings:?} {service:?} {failed:?} {failed}");
    assert!(!shown.contains(KEY), "{shown}");
}

#[tokio::test]
async fn a_live_connection_sends_receives_waits_and_ends() {
    let (listener, address) = listener().await;
    let served = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("a connection");
        let mut socket = tokio_tungstenite::accept_async(stream).await.expect("a handshake");
        let bye = Frame::text("bye");
        while let Some(Ok(frame)) = socket.next().await
            && frame != bye
        {
            socket.send(frame).await.expect("echoed");
        }
        socket.close(None).await.expect("closed");
    });
    let mut session = entered(&address).connect("v1/live").await.expect("connected");
    let soon = Duration::from_secs(5);
    for message in [Message::Text("hello".into()), Message::Binary(vec![0, 159, 146])] {
        session.send(message.clone()).await.expect("sent");
        assert_eq!(session.receive(soon).await, Ok(Some(message)));
    }
    assert_eq!(
        session.receive(Duration::from_millis(50)).await,
        Err(ServiceError::Timeout)
    );
    session.send(Message::Text("bye".into())).await.expect("still open");
    assert_eq!(session.receive(soon).await, Ok(None));
    served.await.expect("served");
}

#[tokio::test]
async fn dropping_a_live_connection_closes_it() {
    let (listener, address) = listener().await;
    let served = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("a connection");
        let mut socket = tokio_tungstenite::accept_async(stream).await.expect("a handshake");
        matches!(socket.next().await, None | Some(Err(_)))
    });
    drop(entered(&address).connect("v1/live").await.expect("connected"));
    let closed = tokio::time::timeout(Duration::from_secs(5), served).await;
    assert!(closed.expect("in time").expect("served"));
}

#[tokio::test]
async fn an_ordinary_answer_is_not_a_live_connection() {
    let (service, _served) = answering("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
    assert!(matches!(service.connect("live").await, Err(ServiceError::Failed(_))));
}

#[tokio::test]
async fn a_service_that_sends_back_its_key_is_cut_off() {
    let (listener, address) = listener().await;
    let served = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("a connection");
        let mut socket = tokio_tungstenite::accept_async(stream).await.expect("a handshake");
        socket.send(Frame::text(format!("you are {KEY}"))).await.expect("sent");
        socket
    });
    let mut session = entered(&address).connect("v1/live").await.expect("connected");
    let refused = session.next().await.expect_err("a key came back");
    assert!(!format!("{refused:?} {refused}").contains(KEY), "{refused}");
    drop(served.await.expect("served"));
}

#[test]
fn a_live_address_follows_the_same_rules_as_any_other() {
    let enters = |address: &str| {
        Service::new(&Entered {
            address,
            ..Entered::default()
        })
        .map(|service| service.host())
    };
    assert_eq!(enters("wss://voice.example.com/v1"), Ok("voice.example.com".to_owned()));
    assert_eq!(enters("ws://127.0.0.1:9000/v1"), Ok("127.0.0.1:9000".to_owned()));
    for refused in ["ws://93.184.216.34/v1", "wss://user:pass@voice.example.com"] {
        assert!(matches!(enters(refused), Err(ServiceError::Refused(_))), "{refused}");
    }
}

const PART: &str = "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Length: 4\r\n";

#[tokio::test]
async fn a_recording_is_opened_where_the_listener_is() {
    let (listener, address) = listener().await;
    let served = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let asked = head(&mut stream).await;
        let reply = format!("{PART}Content-Range: bytes 6-9/10\r\n\r\n6789");
        stream.write_all(reply.as_bytes()).await.expect("sent");
        asked
    });
    let mut media = entered(&address).media("v1/songs/tide", 6).await.expect("a recording");
    assert_eq!((media.start, media.length, media.incoming.status()), (6, Some(10), 206));
    assert_eq!(media.incoming.read().await, Ok(Some(b"6789".to_vec())));
    assert_eq!(media.incoming.read().await, Ok(None));
    let asked = served.await.expect("served");
    assert!(asked.contains("range: bytes=6-\r\n"), "{asked}");
}

#[tokio::test]
async fn a_service_that_ignores_the_range_says_it_sent_the_start() {
    let (service, _served) = answering("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n0123456789").await;
    let media = service.media("song", 6).await.expect("a recording");
    assert_eq!((media.start, media.length, media.incoming.status()), (0, Some(10), 200));
}

#[tokio::test]
async fn a_whole_recording_is_asked_for_without_a_range() {
    let (service, served) = answering("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nab").await;
    let media = service.media("song", 0).await.expect("a recording");
    assert_eq!((media.start, media.length), (0, Some(2)));
    let asked = served.await.expect("served");
    assert!(!asked.contains("range:"), "{asked}");
}

#[tokio::test]
async fn another_part_than_the_one_asked_for_is_never_passed_on() {
    for reply in [
        "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 5-8/10\r\n\r\n5678",
        "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: songs 6-9/10\r\n\r\n6789",
        "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\n\r\n6789",
    ] {
        let (service, _served) = answering(reply).await;
        let refused = service.media("song", 6).await.err();
        assert!(matches!(refused, Some(ServiceError::Failed(_))), "{reply}: {refused:?}");
    }
}

#[tokio::test]
async fn a_place_past_the_end_says_how_long_the_recording_is() {
    let (service, _served) =
        answering("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nContent-Range: bytes */10\r\n\r\n").await;
    let media = service.media("song", 40).await.expect("an answer");
    assert_eq!(
        (media.start, media.length, media.incoming.status()),
        (10, Some(10), 416)
    );
}
