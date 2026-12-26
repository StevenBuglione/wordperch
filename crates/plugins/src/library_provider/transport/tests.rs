mod service;

use super::{Arc, Failure, MAX_REQUESTS, Permit, Remote, exposed, json};
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn configured_destination_cannot_be_changed_by_the_component() {
    for origin in [
        "file:///library",
        "https://user@books.example/",
        "https://books.example/?secret",
        "https://books.example/#key",
    ] {
        assert!(Remote::new(origin, None, false, Arc::new(|| true)).is_none());
    }
    let remote = Remote::new("https://books.example/shelf", None, false, Arc::new(|| true)).expect("valid origin");
    let call = remote.request("private", Permit::Read).expect("linked reader");
    for path in [
        "../secret",
        "./secret",
        "/private",
        "//evil.example",
        "https://evil.example",
        "%2e%2E/secret",
        "%252e/secret",
        "x%2F..",
        "x%5c",
        "x#fragment",
        "x\n/",
        "x\\y",
    ] {
        assert_eq!(call.destination(path), Err(Failure::ACCESS_DENIED), "{path}");
    }
    assert_eq!(
        call.destination("series?name=a%2Fb").expect("valid path").as_str(),
        "https://books.example/shelf/series?name=a%2Fb"
    );
    assert!(exposed(&json!({"field":[{"name":"token private"}]}), "private"));
    assert!(exposed(&json!({"private":1}), "private"));
}

#[tokio::test]
async fn permission_and_invocation_are_both_required_and_revocation_wins() {
    let allowed = Arc::new(AtomicBool::new(true));
    let check = Arc::clone(&allowed);
    let remote = Remote::new(
        "https://books.example",
        None,
        true,
        Arc::new(move || check.load(Ordering::SeqCst)),
    )
    .expect("configured");
    let mut call = remote.request("private", Permit::Read).expect("reader");
    let path = r#"{"path":"api/book","book":"1"}"#;
    for action in ["download", "post", "put", "delete"] {
        assert_eq!(call.execute(action, path, None).await, Err(Failure::ACCESS_DENIED));
    }
    assert_eq!(
        call.execute("get", r#"{"path":"api/book","body":{}}"#, None).await,
        Err(Failure::ACCESS_DENIED)
    );
    let mut download = remote.request("private", Permit::Content("2", 1)).expect("content");
    assert_eq!(
        download.execute("download", path, None).await,
        Err(Failure::ACCESS_DENIED)
    );
    call.calls = MAX_REQUESTS;
    assert_eq!(call.execute("get", path, None).await, Err(Failure::CONTRACT));
    let mut edit = remote.request("private", Permit::Modify).expect("writer");
    allowed.store(false, Ordering::SeqCst);
    assert_eq!(edit.execute("post", path, None).await, Err(Failure::ACCESS_DENIED));
}

#[test]
fn credentials_returned_by_the_service_are_removed_before_the_guest_receives_the_reply() {
    let mut data =
        json!({"username":"Reader","authKeys":[{"key":"secret"}],"devices":[{"token":"second","name":"desk"}]});
    super::redact(&mut data);
    assert_eq!(data, json!({"username":"Reader","devices":[{"name":"desk"}]}));
}
