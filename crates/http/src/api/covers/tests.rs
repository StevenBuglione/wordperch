use super::*;

mod everyone;
mod wall;

fn parsed(method: &Method, local: &str) -> Option<String> {
    route(method, local).map(|r| format!("{r:?}"))
}

#[test]
fn names_the_cover_and_wall_routes() {
    let get = Method::GET;
    assert_eq!(
        parsed(&get, "books/b%201/cover").as_deref(),
        Some(r#"Cover { display: false, book: "b 1" }"#)
    );
    assert_eq!(
        parsed(&get, "display/covers/b1").as_deref(),
        Some(r#"Cover { display: true, book: "b1" }"#)
    );
    assert_eq!(parsed(&get, "showcase").as_deref(), Some("Showcase"));
    assert_eq!(parsed(&get, "showcase/%2B3").as_deref(), Some(r#"ShowcaseCover("+3")"#));
    for other in [
        "books/b1/covers",
        "books//cover",
        "showcase/",
        "showcase/1/2",
        "display/covers/a/b",
    ] {
        assert_eq!(parsed(&get, other), None, "{other}");
    }
    assert_eq!(parsed(&Method::HEAD, "showcase"), None);
    assert_eq!(parsed(&Method::POST, "books/b1/cover"), None);
}

#[test]
fn reads_a_type_file_as_a_content_type() {
    for (text, written) in [
        ("image/png", "image/png"),
        ("IMAGE/PNG", "IMAGE/PNG"),
        ("", "*/*"),
        (" * ", "*/*"),
        ("image /png", "image/png"),
        ("\timage/png\t", "image/png"),
        ("\u{a0}image/png", "image/png"),
    ] {
        let value = content_type(text).unwrap().unwrap();
        assert_eq!(value.as_bytes(), written.as_bytes(), "{text:?}");
    }
    assert_eq!(content_type("é/x").unwrap().unwrap().as_bytes(), b"\xe9/x");
    for bad in ["garbage", "/png", "image/", "image/p ng", "a/b/c"] {
        assert_eq!(content_type(bad), Err(format!("Bad Content-Type format: {bad}")));
    }
    assert_eq!(content_type("image/png; q=1"), Ok(None));
}
