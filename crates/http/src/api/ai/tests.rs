use super::*;

fn accept(value: &str) -> Parts {
    let request = axum::http::Request::builder()
        .header(header::ACCEPT, value)
        .body(())
        .unwrap();
    request.into_parts().0
}

#[test]
fn only_a_request_that_takes_no_json_is_refused_json() {
    for value in [
        "application/x-ndjson",
        "text/plain",
        "text/*",
        "application/x-ndjson, text/plain;q=0.5",
    ] {
        assert!(ndjson_only(&accept(value)), "{value}");
    }
    for value in [
        "application/json",
        "APPLICATION/JSON",
        "application/*",
        "*/*",
        "application/x-ndjson, */*;q=0.1",
    ] {
        assert!(!ndjson_only(&accept(value)), "{value}");
    }
    let none = axum::http::Request::builder().body(()).unwrap().into_parts().0;
    assert!(!ndjson_only(&none));
}

#[test]
fn routes_are_matched_by_path_and_method() {
    let get = &Method::GET;
    assert!(matches!(
        route(get, "me/ai/tasks/events"),
        Some(Route::Events { display: false })
    ));
    assert!(matches!(
        route(get, "display/me/ai/tasks"),
        Some(Route::Tasks { display: true })
    ));
    assert!(matches!(route(get, "me/ai/tasks/a%20b"), Some(Route::Task { id, .. }) if id == "a b"));
    assert!(matches!(
        route(&Method::POST, "me/ai/threads/t/stop"),
        Some(Route::Stop { .. })
    ));
    assert!(matches!(
        route(&Method::POST, "display/me/ai/threads/t/messages"),
        Some(Route::Send { display: true, .. })
    ));
    assert!(matches!(route(get, "admin/ai/tasks"), Some(Route::Admin)));
    assert!(matches!(
        route(&Method::POST, "admin/ai/tasks/a%20b/cancel"),
        Some(Route::AdminCancel { id }) if id == "a b"
    ));
    assert!(matches!(
        route(&Method::POST, "me/ai/projects"),
        Some(Route::Space(SpaceRoute::Project(_)))
    ));
}

#[test]
fn other_paths_and_methods_reach_no_route() {
    let get = &Method::GET;
    for (method, path) in [
        (&Method::POST, "display/me/ai/projects"),
        (get, "me/ai/tasks/"),
        (get, "me/ai/openrouter"),
        (get, "me/ai/tasks/a/b"),
        (&Method::GET, "admin/ai/tasks/"),
        (&Method::POST, "admin/ai/tasks"),
        (&Method::POST, "admin/ai/tasks/a/b/cancel"),
        (&Method::GET, "display/admin/ai/tasks"),
    ] {
        assert!(route(method, path).is_none(), "{path}");
    }
}
