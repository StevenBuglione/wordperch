use std::sync::atomic::{AtomicUsize, Ordering};

use axum::extract::{Request, State};
use axum::response::Response;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt as _, StreamExt as _};
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};
use wordperch_accounts_api::reading_apps::ReadingApps as _;

use super::*;

type Apps = <Tested as Services>::AccountsReadingApps;

async fn served<S: Services>(State(api): State<Arc<Api<S>>>, request: Request) -> Response {
    Box::pin(api.serve(request)).await.unwrap()
}

fn app<S: Services>(api: Arc<Api<S>>) -> axum::Router {
    axum::Router::new().fallback(served::<S>).with_state(api)
}

async fn first_said(standing: &'static Standing) -> String {
    let world = standing_world(standing);
    let app = app(Arc::clone(&world.api));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut asked = format!("ws://{address}/api/v2/me/voice/live")
        .into_client_request()
        .unwrap();
    asked.headers_mut().insert("origin", HeaderValue::from_static(ORIGIN));
    for &(name, value) in standing.headers {
        asked.headers_mut().insert(name, HeaderValue::from_static(value));
    }
    let stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let mut socket = match tokio_tungstenite::client_async(asked, stream).await {
        Ok((socket, _)) => socket,
        Err(SocketError::Http(reply)) => return reply.status().as_u16().to_string(),
        Err(other) => panic!("{other}"),
    };
    let open = json!({ "type": "open", "bookId": LANTERN, "numbered": true, "live": true });
    drop(socket.send(Message::text(open.to_string())).await);
    while let Some(Ok(message)) = tokio::time::timeout(Duration::from_secs(10), socket.next())
        .await
        .unwrap()
    {
        if let Message::Text(text) = message {
            let said: Value = serde_json::from_str(&text).unwrap();
            return format!("{} {}", text_at(&said, "type"), text_at(&said, "code"));
        }
    }
    "closed".to_owned()
}

fn text_at<'a>(said: &'a Value, name: &str) -> &'a str {
    said.get(name).and_then(Value::as_str).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_talk_opens_only_for_someone_signed_in_who_may_use_ai() {
    for (name, wanted) in [
        ("nobody", "denied sign_in_required"),
        ("tv", "denied sign_in_required"),
        ("code-alone", "denied sign_in_required"),
        ("no-ai", "denied permission_denied"),
        ("key-library", "403"),
        ("key-server", "403"),
        ("key-revoked", "401"),
    ] {
        assert_eq!(first_said(named(name)).await, wanted, "{name}");
    }
    let reader = first_said(named("reader")).await;
    assert!(
        !["permission_denied", "sign_in_required"]
            .iter()
            .any(|code| reader.contains(code)),
        "{reader}"
    );
    for name in ["admin-closed", "admin-open", "code-and-reader"] {
        assert_eq!(first_said(named(name)).await, reader, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_link_works_once_without_a_sign_in_and_nothing_else_does() {
    const EXPORTS: [&str; 2] = ["/api/v2/me/export", "/api/v2/highlights/export"];
    let world = standing_world(named("reader"));
    let made_up = "z".repeat(43);
    for export in EXPORTS {
        let link = format!("{export}-link");
        let body = json!({ "format": if export.contains("me/") { "json" } else { "markdown" } });
        assert_eq!(sent(&world, "POST", &link, &[], &body).await.0, 401, "{link}");
        let (status, made) = sent(&world, "POST", &link, &SIGNED_IN, &body).await;
        assert_eq!(status, 200, "{link}: {made}");
        let made: Value = serde_json::from_str(&made).unwrap();
        let path = format!("/{}", text_at(&made, "path"));
        assert_eq!(
            sent(&world, "GET", &path, &WITH_THE_KEY, &Value::Null).await.0,
            403,
            "{export}"
        );
        assert_eq!(sent(&world, "GET", &path, &[], &Value::Null).await.0, 200, "{export}");
        assert_eq!(sent(&world, "GET", &path, &[], &Value::Null).await.0, 401, "{export}");
    }
    for path in [EXPORTS[0], EXPORTS[1], "/api/v2/editions/e1/content"] {
        for query in ["", "?ticket=", "?ticket=short", &format!("?ticket={made_up}")] {
            let (status, said) = sent(&world, "GET", &format!("{path}{query}"), &[], &Value::Null).await;
            assert!(
                status == 401 && said.contains("sign_in_required"),
                "{path}{query}: {status} {said}"
            );
        }
    }
    let elsewhere = format!("/api/v2/books?ticket={made_up}");
    assert_eq!(sent(&world, "GET", &elsewhere, &[], &Value::Null).await.0, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_in_the_reader_cookie_signs_nobody_in() {
    let world = standing_world(named("key-library"));
    let key = WITH_THE_KEY[0].1.strip_prefix("Bearer ").unwrap();
    let cookie = format!("wordperch-reader={key}");
    let in_the_cookie = [("cookie", cookie.as_str())];
    for path in [
        "/api/v2/me",
        "/api/v2/books",
        "/api/v2/highlights",
        "/api/v2/me/plugins",
    ] {
        let (status, said) = sent(&world, "GET", path, &in_the_cookie, &Value::Null).await;
        assert!(
            status == 401 && said.contains("sign_in_required"),
            "{path}: {status} {said}"
        );
    }
    let books = sent(&world, "GET", "/api/v2/books", &WITH_THE_KEY, &Value::Null).await;
    assert_ne!(books.0, 401, "{}", books.1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_refused_on_addresses_served_outside_the_api() {
    let world = standing_world(named("key-library"));
    for path in ["/health/live", "/api/v2/release", "/release-notes"] {
        let mut asked = axum::http::Request::builder().uri(path);
        let open = world.api.refuse_key(asked.body(Body::empty()).unwrap()).await;
        assert!(open.is_ok(), "{path} without a key");
        asked = axum::http::Request::builder().uri(path);
        for (name, value) in WITH_THE_KEY {
            asked = asked.header(name, value);
        }
        let refused = world.api.refuse_key(asked.body(Body::empty()).unwrap()).await;
        assert_eq!(refused.unwrap_err().status(), 403, "{path} with a key");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_upload_is_received_to_its_end() {
    let world = standing_world(named("reader"));
    let pieces = 40_usize;
    let received = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&received);
    let body = futures_util::stream::iter(0..pieces).map(move |_| {
        counted.fetch_add(1, Ordering::Relaxed);
        Ok::<_, std::io::Error>(vec![0_u8; 64 * 1024])
    });
    let asked = axum::http::Request::builder()
        .method("POST")
        .uri("/api/v2/me/fonts")
        .header("origin", ORIGIN)
        .header("content-type", "application/octet-stream")
        .body(Body::from_stream(body))
        .unwrap();
    let reply = Box::pin(world.api.serve(asked)).await.unwrap();
    assert_eq!(reply.status().as_u16(), 401);
    assert_eq!(received.load(Ordering::Relaxed), pieces);
}

async fn read_with(world: &World, login: &str, secret: &str, path: &str) -> (u16, String) {
    let password = STANDARD.encode(format!("{login}:{secret}"));
    let asked = axum::http::Request::builder()
        .uri(path)
        .header("authorization", format!("Basic {password}"))
        .body(Body::empty())
        .unwrap();
    let reply = Box::pin(world.api.serve(asked)).await.unwrap();
    let status = reply.status().as_u16();
    let body = to_bytes(reply.into_body(), 1 << 22).await.unwrap();
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reading_app_opens_only_what_its_person_may_read_and_download() {
    let world = standing_world(named("admin-open"));
    let app = Apps::create(&world.db, "r1", "Reading app", now()).unwrap();
    let login = app.password.login.as_str();
    let secret = app.secret.as_str();
    let file = format!("/opds/books/{LANTERN}/file");
    assert_eq!(read_with(&world, login, secret, "/opds/").await.0, 200);
    let (_, allowed) = read_with(&world, login, secret, &file).await;
    assert!(!allowed.contains("download_denied"), "{allowed}");
    assert_eq!(read_with(&world, login, "wrong", "/opds/").await.0, 401);

    world
        .db
        .execute_batch("UPDATE reader_permission SET download=0;")
        .unwrap();
    assert_eq!(read_with(&world, login, secret, "/opds/").await.0, 200);
    let (status, said) = read_with(&world, login, secret, &file).await;
    assert!(status == 403 && said.contains("download_denied"), "{status} {said}");

    for (path, wanted) in [
        ("/api/v2/me", 401),
        ("/api/v2/books", 401),
        ("/api/v2/admin/readers", 403),
    ] {
        assert_eq!(read_with(&world, login, secret, path).await.0, wanted, "{path}");
    }
    Apps::revoke(&world.db, "r1", &app.password.id, now()).unwrap();
    assert_eq!(read_with(&world, login, secret, "/opds/").await.0, 401);
}
