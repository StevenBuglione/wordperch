use super::*;

mod described;

#[test]
fn routes_are_matched_by_path_and_method() {
    let post = &Method::POST;
    assert!(matches!(
        route(post, "books/b/ask"),
        Some(Route::Ask { display: false, .. })
    ));
    assert!(matches!(
        route(post, "display/books/b/ask"),
        Some(Route::Ask { display: true, .. })
    ));
    assert!(matches!(route(post, "books/a%20b/word"), Some(Route::Word { book }) if book == "a b"));
    assert!(matches!(
        route(&Method::GET, "display/books/b/xray/person"),
        Some(Route::Person { display: true, .. })
    ));
    assert!(matches!(
        route(post, "books/b/xray/person"),
        Some(Route::Describe { .. })
    ));
    for (method, path) in [
        (post, "display/books/b/word"),
        (&Method::GET, "books/b/ask"),
        (post, "books/b/study"),
        (post, "books/b/c/ask"),
    ] {
        assert!(route(method, path).is_none(), "{path}");
    }
}
