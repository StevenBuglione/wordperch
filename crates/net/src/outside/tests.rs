use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use super::*;

async fn answering(replies: Vec<String>) -> (String, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (heard, asked) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        for reply in replies {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut seen = Vec::new();
            let mut part = [0; 4096];
            while !seen.windows(4).any(|end| end == b"\r\n\r\n") {
                let read = stream.read(&mut part).await.unwrap();
                seen.extend_from_slice(&part[..read]);
            }
            heard.send(String::from_utf8(seen).unwrap()).unwrap();
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (base, asked)
}

fn fine(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn to(address: &str) -> String {
    format!("HTTP/1.1 302 Found\r\nLocation: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
}

fn courier(hosts: &[&str], key: Option<Key>, loopback: bool) -> Courier {
    let hosts = hosts.iter().map(|host| (*host).to_owned()).collect();
    Courier::new("test", hosts, key, Duration::ZERO, loopback).unwrap()
}

fn key(place: KeyPlace) -> Key {
    Key {
        host: "127.0.0.1".to_owned(),
        place,
        secret: Zeroizing::new("s3cret".to_owned()),
    }
}

fn get(address: String) -> Asked {
    Asked {
        address,
        ..Asked::default()
    }
}

#[test]
fn only_the_listed_public_hosts_over_https_are_asked() {
    let asks = courier(&["openlibrary.org", "*.wikimedia.org", "10.0.0.8"], None, false);
    for fine in [
        "https://openlibrary.org/search.json?q=a",
        "https://upload.wikimedia.org/a.jpg",
        "https://OPENLIBRARY.org/",
    ] {
        assert!(asks.allowed(fine).is_ok(), "{fine}");
    }
    for wrong in [
        "http://openlibrary.org/",
        "https://openlibrary.org.example/",
        "https://openlibrary.org:8443/",
        "https://name:word@openlibrary.org/",
        "https://wikimedia.org/",
        "https://10.0.0.8/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "file:///etc/passwd",
        "openlibrary.org",
    ] {
        assert!(asks.allowed(wrong).is_err(), "{wrong}");
    }
}

#[tokio::test]
async fn a_listed_name_that_points_home_is_not_asked() {
    let asks = courier(&["localhost"], None, false);
    let mut budget = Budget::of(5);
    let answer = asks.send(&get("https://localhost/".to_owned()), 10, &mut budget).await;
    assert_eq!(answer.err(), Some(Failure::Unreachable));
}

#[tokio::test]
async fn each_step_to_another_address_is_checked() {
    let (base, mut asked) = answering(vec![to("/there"), fine("found")]).await;
    let asks = courier(&["127.0.0.1"], None, true);
    let mut budget = Budget::of(5);
    let reply = asks.send(&get(format!("{base}/here")), 10, &mut budget).await.unwrap();
    assert_eq!((reply.status, reply.body.as_slice()), (200, b"found".as_slice()));
    assert_eq!(budget.used(), 2);
    assert!(asked.recv().await.unwrap().starts_with("GET /here "));
    assert!(asked.recv().await.unwrap().starts_with("GET /there "));

    let (base, _asked) = answering(vec![to("https://elsewhere.example/")]).await;
    let answer = asks.send(&get(base), 10, &mut budget).await;
    assert_eq!(
        answer.err(),
        Some(Failure::Refused(
            "elsewhere.example isn't one of this plugin's hosts.".to_owned()
        ))
    );
}

#[tokio::test]
async fn the_key_goes_only_to_its_own_host_and_never_shows() {
    let (base, mut asked) = answering(vec![fine(""), fine("")]).await;
    let bearer = key(KeyPlace::Header {
        name: "authorization".to_owned(),
        before: "Bearer ".to_owned(),
    });
    assert!(!format!("{bearer:?}").contains("s3cret"));
    let mut budget = Budget::of(5);
    let asks = courier(&["127.0.0.1"], Some(bearer), true);
    asks.send(&get(base.clone()), 10, &mut budget).await.unwrap();
    assert!(asked.recv().await.unwrap().contains("Bearer s3cret"));
    let mut other = key(KeyPlace::Query {
        name: "api_key".to_owned(),
    });
    other.host = "elsewhere.example".to_owned();
    let asks = courier(&["127.0.0.1"], Some(other), true);
    asks.send(&get(base), 10, &mut budget).await.unwrap();
    assert!(!asked.recv().await.unwrap().contains("s3cret"));
}

#[tokio::test]
async fn a_form_a_long_reply_and_a_spent_day_are_handled() {
    let (base, mut asked) = answering(vec![fine("ok"), fine("far too long")]).await;
    let asks = courier(&["127.0.0.1"], None, true);
    let mut budget = Budget::of(2);
    let form = Asked {
        address: base.clone(),
        headers: vec![("accept".to_owned(), "application/json".to_owned())],
        body: Some(("{}".to_owned(), "application/json".to_owned())),
    };
    asks.send(&form, 10, &mut budget).await.unwrap();
    let heard = asked.recv().await.unwrap();
    assert!(heard.starts_with("POST / ") && heard.contains("WordPerch-plugin/test"));
    let long = asks.send(&get(base.clone()), 5, &mut budget).await;
    assert_eq!(long.err(), Some(Failure::TooLarge));
    let spent = asks.send(&get(base.clone()), 5, &mut budget).await;
    assert_eq!(spent.err(), Some(Failure::Spent));
    let mut own = get(base);
    own.headers = vec![("Cookie".to_owned(), "a=b".to_owned())];
    assert!(matches!(
        asks.send(&own, 5, &mut budget).await,
        Err(Failure::Refused(_))
    ));
}

#[test]
fn a_request_names_the_plugin_and_the_contact_when_there_is_one() {
    assert_eq!(agent("wikipedia", None), "WordPerch-plugin/wikipedia");
    assert_eq!(
        agent("wikipedia", Some("https://project.example")),
        "WordPerch-plugin/wikipedia (+https://project.example)"
    );
}

#[tokio::test]
async fn requests_to_one_source_are_spaced_out() {
    let (address, _asked) = answering(vec![fine("one"), fine("two"), fine("three")]).await;
    let gap = Duration::from_millis(400);
    let asks = Courier::new("test", vec!["127.0.0.1".to_owned()], None, gap, true).unwrap();
    let begun = std::time::Instant::now();
    let mut budget = Budget::of(9);
    for _ in 0..3 {
        asks.send(&get(address.clone()), 10, &mut budget).await.unwrap();
    }
    assert!(begun.elapsed() >= gap * 2, "{:?}", begun.elapsed());
}
