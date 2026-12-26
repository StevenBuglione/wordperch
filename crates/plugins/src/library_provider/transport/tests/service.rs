use serde_json::Value;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use super::super::{MAX_IMAGE, MAX_JSON, Request, instruction};
use super::{Arc, AtomicBool, Failure, Ordering, Permit, Remote, json};

const KEY: &str = "reader-key";

fn said(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head = format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n");
    [head.as_bytes(), body].concat()
}

fn answer(head: &str) -> Vec<u8> {
    let path = head.split(' ').nth(1).unwrap_or_default();
    let holds = |header: &str| head.to_ascii_lowercase().contains(header);
    match path {
        "/moved" => said("302 Found", "Location: /named\r\n", b""),
        "/named" if holds("x-api-key: reader-key\r\n") => said("200 OK", "", br#"{"by":"header","token":"x"}"#),
        "/named" if holds("authorization: bearer reader-key\r\n") => said("200 OK", "", br#"{"by":"bearer"}"#),
        "/leaks" => said("200 OK", "", br#"{"note":"it was reader-key"}"#),
        "/empty" | "/library/v1/file/none" => said("200 OK", "", b""),
        "/text" => said("200 OK", "Content-Type: text/plain; charset=utf-8\r\n", b"saved"),
        "/image" => said("200 OK", "Content-Type: image/png; x=y\r\n", b"dots"),
        "/page" => said("200 OK", "Content-Type: text/html\r\n", b"<p>"),
        "/no-image" => said("200 OK", "Content-Type: image/png\r\n", b""),
        "/big-image" => said("200 OK", "Content-Type: image/png\r\n", &vec![0; MAX_IMAGE + 1]),
        "/big" => said("200 OK", "", &vec![b' '; MAX_JSON + 1]),
        "/search" => said("200 OK", "Pagination: {\"total\":2}\r\n", b"[1,2]"),
        "/search-badly" => said("200 OK", "Pagination: two\r\n", b"[1,2]"),
        "/library/v1/file/b1" => said("200 OK", "", b"the book"),
        "/library/v1/file/cut" => b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\ncut".to_vec(),
        "/library/v1/file/long" => b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nlonger than allowed".to_vec(),
        _ => said(&format!("{} Said", path.trim_start_matches('/')), "", b""),
    }
}

async fn asked(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") && !head.starts_with(b"\x16") {
        let Ok(byte) = stream.read_u8().await else { break };
        head.push(byte);
    }
    if head.starts_with(b"\x16") {
        drop(stream.read(&mut [0; 8192]).await);
    }
    head
}

async fn service() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    drop(tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let head = asked(&mut stream).await;
            drop(stream.write_all(&answer(&String::from_utf8_lossy(&head))).await);
            drop(stream.shutdown().await);
        }
    }));
    address.to_string()
}

async fn remote(writable: bool) -> Remote {
    let base = format!("http://{}", service().await);
    Remote::new(&base, None, writable, Arc::new(|| true))
        .expect("a service")
        .with_queries(vec!["search".into(), "search-badly".into()])
}

async fn ask(call: &mut Request, op: &str, path: &str) -> Result<String, Failure> {
    call.execute(op, &json!({ "path": path }).to_string(), None).await
}

#[tokio::test]
async fn each_answer_of_the_service_becomes_the_failure_a_reader_can_understand() {
    let remote = remote(false).await;
    let mut call = remote.request(KEY, Permit::Read).expect("a reader");
    for (path, failure) in [
        ("moved", Failure::REDIRECT_DENIED),
        ("401", Failure::KEY_REJECTED),
        ("403", Failure::ACCESS_DENIED),
        ("404", Failure::NOT_FOUND),
        ("408", Failure::UNAVAILABLE),
        ("429", Failure::UNAVAILABLE),
        ("503", Failure::UNAVAILABLE),
        ("418", Failure::CONTRACT),
    ] {
        assert_eq!(ask(&mut call, "get", path).await, Err(failure), "{path}");
    }
}

#[tokio::test]
async fn the_key_goes_where_the_plugin_says_and_never_comes_back() {
    let remote = remote(false).await;
    let mut call = remote.request(KEY, Permit::Read).expect("a reader");
    let named = ask(&mut call, "get", "named").await;
    assert_eq!(named.as_deref(), Ok(r#"{"by":"header"}"#));
    let bearer = call.execute("get", r#"{"path":"named","bearer":true}"#, None).await;
    assert_eq!(bearer.as_deref(), Ok(r#"{"by":"bearer"}"#));
    assert_eq!(ask(&mut call, "get", "leaks").await, Err(Failure::CONTRACT));
    let mut odd = remote.request("two\nlines", Permit::Read).expect("a reader");
    assert_eq!(ask(&mut odd, "get", "named").await, Err(Failure::KEY_REJECTED));
    for key in ["", &"k".repeat(8193)] {
        assert_eq!(remote.request(key, Permit::Read).err(), Some(Failure::KEY_REJECTED));
    }
}

#[tokio::test]
async fn pictures_are_small_and_really_pictures() {
    let remote = remote(false).await;
    let mut call = remote.request(KEY, Permit::Read).expect("a reader");
    let image = ask(&mut call, "image", "image").await;
    let image: Value = serde_json::from_str(&image.expect("a picture")).expect("json");
    assert_eq!(image, json!({"mime": "image/png", "data": "ZG90cw=="}));
    for path in ["page", "no-image", "big-image"] {
        assert_eq!(ask(&mut call, "image", path).await, Err(Failure::NOT_FOUND), "{path}");
    }
}

#[tokio::test]
async fn an_answer_is_json_of_a_bounded_size_with_its_page() {
    let remote = remote(true).await;
    let mut call = remote.request(KEY, Permit::Read).expect("a reader");
    assert_eq!(ask(&mut call, "get", "empty").await.as_deref(), Ok("null"));
    assert_eq!(ask(&mut call, "get", "text").await, Err(Failure::CONTRACT));
    let found = ask(&mut call, "query", "search").await;
    let found: Value = serde_json::from_str(&found.expect("a page")).expect("json");
    assert_eq!(found, json!({"data": [1, 2], "pagination": {"total": 2}}));
    assert_eq!(ask(&mut call, "query", "search-badly").await, Err(Failure::CONTRACT));
    assert_eq!(ask(&mut call, "query", "named").await, Err(Failure::ACCESS_DENIED));
    assert_eq!(ask(&mut call, "get", "big").await, Err(Failure::TOO_LARGE));
    let mut edit = remote.request(KEY, Permit::Modify).expect("a writer");
    for op in ["put", "post", "delete"] {
        let saved = edit.execute(op, r#"{"path":"text","body":{"read":true}}"#, None).await;
        assert_eq!(saved.as_deref(), Ok("null"), "{op}");
    }
}

#[tokio::test]
async fn a_book_arrives_whole_within_its_limit_and_once() {
    let remote = remote(false).await;
    let (sink, mut received) = mpsc::channel(4);
    let fetch = async |book: &str, limit: u64| {
        let mut call = remote.request(KEY, Permit::Content(book, limit)).expect("a book");
        let input = json!({ "book": book }).to_string();
        let first = call.execute("file", &input, Some(&sink)).await;
        let again = call.execute("file", &input, Some(&sink)).await;
        (first, again)
    };
    let (first, again) = fetch("b1", 8).await;
    let receipt: Value = serde_json::from_str(&first.expect("a receipt")).expect("json");
    assert_eq!((&receipt["size"], &receipt["declared"]), (&json!(8), &json!(8)));
    assert_eq!(receipt["sha256"], json!(crate::package::sha256(b"the book")));
    assert_eq!(received.recv().await.as_deref(), Some(b"the book".as_slice()));
    assert_eq!(again, Err(Failure::CONTRACT), "one book for each request");
    assert_eq!(fetch("b1", 7).await.0, Err(Failure::TOO_LARGE));
    assert_eq!(fetch("long", 7).await.0, Err(Failure::TOO_LARGE));
    assert_eq!(fetch("none", 7).await.0, Err(Failure::INCOMPLETE));
    assert_eq!(fetch("cut", 9).await.0, Err(Failure::INCOMPLETE));
    drop(received);
    assert_eq!(fetch("b1", 8).await.0, Err(Failure::UNAVAILABLE));
}

#[tokio::test]
async fn a_book_stops_when_the_owner_takes_the_permission_back() {
    let base = format!("http://{}", service().await);
    let asked = Arc::new(AtomicBool::new(false));
    let once = Arc::clone(&asked);
    let approved = move || !once.swap(true, Ordering::SeqCst);
    let remote = Remote::new(&base, None, false, Arc::new(approved)).expect("a service");
    let mut call = remote.request(KEY, Permit::Content("b1", 8)).expect("a book");
    assert_eq!(remote.request(KEY, Permit::Read).err(), Some(Failure::UNAVAILABLE));
    asked.store(false, Ordering::SeqCst);
    let (sink, mut received) = mpsc::channel(4);
    let result = call.execute("file", r#"{"book":"b1"}"#, Some(&sink)).await;
    assert_eq!(result, Err(Failure::ACCESS_DENIED));
    assert!(received.try_recv().is_err(), "nothing was passed on");
}

#[test]
fn a_standard_question_goes_to_its_own_address_only() {
    let path = |op: &str, input: &str| instruction(op, input).map(|query| query.path);
    assert_eq!(path("account", "{}").as_deref(), Ok("library/v1/account"));
    assert_eq!(
        path("cover", r#"{"book":"b_1-2"}"#).as_deref(),
        Ok("library/v1/cover/b_1-2")
    );
    assert_eq!(
        path("series", r#"{"series":"7"}"#).as_deref(),
        Ok("library/v1/series/7")
    );
    assert_eq!(path("cover", r#"{"book":"../admin"}"#), Err(Failure::CONTRACT));
    assert_eq!(path("cover", "no json"), Err(Failure::CONTRACT));
    assert_eq!(path("get", r#"{"path":"a","extra":1}"#), Err(Failure::CONTRACT));
    assert_eq!(path("shutdown", "{}"), Err(Failure::UNSUPPORTED));
}

#[tokio::test]
async fn a_service_that_is_gone_or_not_secure_is_told_apart() {
    let address = service().await;
    let secure = Remote::new(&format!("https://{address}"), None, false, Arc::new(|| true)).expect("a service");
    let mut call = secure.request(KEY, Permit::Read).expect("a reader");
    assert_eq!(ask(&mut call, "get", "named").await, Err(Failure::TLS_ERROR));
    let closed = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let gone = format!("http://{}", closed.local_addr().expect("an address"));
    drop(closed);
    let remote = Remote::new(&gone, None, false, Arc::new(|| true)).expect("a service");
    let mut call = remote.request(KEY, Permit::Read).expect("a reader");
    assert_eq!(ask(&mut call, "get", "named").await, Err(Failure::UNAVAILABLE));
}

#[test]
fn an_own_authority_that_cannot_be_read_never_means_the_public_ones() {
    let folder = tempfile::tempdir().expect("a folder");
    let empty = folder.path().join("empty.pem");
    std::fs::write(&empty, "no certificate").expect("written");
    for authority in [folder.path().join("missing.pem"), empty] {
        let remote = Remote::new("https://books.example", Some(&authority), false, Arc::new(|| true));
        assert!(remote.is_none(), "{}", authority.display());
    }
}
