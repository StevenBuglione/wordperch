use serde::Deserialize;

use super::*;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Claim {
    code: String,
    name: String,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rules {
    #[serde(default)]
    hours: Option<f64>,
    #[serde(default)]
    days: Option<i32>,
    #[serde(default)]
    on: Option<bool>,
    #[serde(default)]
    id: Option<Literal>,
    #[serde(default)]
    tags: Vec<String>,
}

fn claim(text: &str) -> Result<Claim, Error> {
    from_str(text)
}

fn rules(text: &str) -> Result<Rules, Error> {
    from_str(text)
}

#[test]
fn reads_a_class_as_kotlinx_does() {
    let ok = Claim {
        code: "c".into(),
        name: "b".into(),
    };
    assert_eq!(claim(r#"{"code":"a" "name":"b","code":"c"}"#), Ok(ok));
    for bad in [
        r#"{,"code":"a","name":"b"}"#,
        r#"{"code":"a","name":"b",}"#,
        r#"{"code":"a",,"name":"b"}"#,
        r#"{"code":"a","name":"b","x":1}"#,
        r#"["a","b"]"#,
        r#"{"code":"a","name":"b"}x"#,
        r#"{"code":"a","name":null}"#,
        r#"{"code":"a","name":1}"#,
        r#"{"code":"a"}"#,
        "",
    ] {
        assert!(claim(bad).is_err(), "{bad}");
    }
}

#[test]
fn reads_primitives_as_kotlinx_does() {
    let read = rules(r#"{"hours":"0x1p3","days":"1e2","on":"TRUE","id":1.50,"tags":["a	b","\ud800x"]}"#);
    assert_eq!(
        read,
        Ok(Rules {
            hours: Some(8.0),
            days: Some(100),
            on: Some(true),
            id: Some(Literal("1.50".into())),
            tags: vec!["a\tb".into(), "?x".into()],
        })
    );
    assert_eq!(rules(r#"{"id":null}"#).map(|r| r.id), Ok(None));
    assert_eq!(rules(r#"{"days":007}"#).map(|r| r.days), Ok(Some(7)));
    for bad in [
        r#"{"days":1.0}"#,
        r#"{"days":2147483648}"#,
        r#"{"hours":NaN}"#,
        r#"{"hours":1e999}"#,
        r#"{"id":[1]}"#,
        r#"{"tags":[,"a"]}"#,
        r#"{"tags":["a" "b"]}"#,
        r#"{"on":tru}"#,
    ] {
        assert!(rules(bad).is_err(), "{bad}");
    }
}

#[test]
fn reads_a_map_and_an_element_as_kotlinx_does() {
    let map: std::collections::BTreeMap<String, i32> = from_str(r#"{"a":"1","a":2}"#).unwrap_or_default();
    assert_eq!(map.get("a"), Some(&2));
    assert!(from_str::<std::collections::BTreeMap<String, i32>>(r#"{"a":1 "b":2}"#).is_err());
    assert_eq!(
        element("[1]2]"),
        Ok(Element::Array(vec![
            Element::Literal {
                content: "1".into(),
                quoted: false
            },
            Element::Literal {
                content: "2".into(),
                quoted: false
            },
        ]))
    );
    assert!(element("[,1]").is_err());
    assert_eq!(from_slice::<Claim>(b"\xff"), Err(Refusal::NotUtf8));
}

#[derive(Debug, Deserialize, PartialEq)]
struct Open {
    #[serde(default = "one")]
    version: i32,
    #[serde(default)]
    notes: Vec<Claim>,
}

const fn one() -> i32 {
    1
}

/// The archive import's reading (`Json { ignoreUnknownKeys = true }`), as the Kotlin server answered each body
/// (`m10-s8c` lane): read, or refused.
#[test]
fn skips_unknown_members_as_kotlinx_does() {
    let open = |text: &str| from_str_ignoring_unknown_keys::<Open>(text);
    for (text, version) in [
        (r#"{"version":"1"}"#, 1),
        (r#"{"x":{a b c}}"#, 1),
        (r#"{"x":hello}"#, 1),
        (r#"{"version":01}"#, 1),
        (r#"{"x":[{"y":"]"}, 1, :], "version":2}"#, 2),
        (r#"{"x":[1 2 3] "version":5}"#, 5),
        ("{\"x\":{\u{1}},\"version\":6}", 6),
        (r#"{"x":{"a":[1,2,{}]},"version":3}"#, 3),
        (r#"{"x":1,"x":{"y"},"version":4}"#, 4),
    ] {
        assert_eq!(open(text).map(|o| o.version), Ok(version), "{text}");
    }
    for bad in [
        "{",
        "not json",
        "\u{feff}{}",
        r#"{"x":[}"#,
        r#"{"x":{]}"#,
        r#"{"x":}"#,
        r#"{"x":{"a":1"#,
        r#"{"x":{"\u00"}}"#,
        "{\"x\":\u{1}}",
        r#"{"x":"\q"}"#,
        r#"{"notes":[],"notes":[1]}"#,
        r#"{"version":1,}"#,
        r#"{"version":1} x"#,
        r#""str""#,
        "[]",
        "",
    ] {
        assert!(open(bad).is_err(), "{bad}");
    }
    assert!(from_str::<Open>(r#"{"x":{a b c}}"#).is_err());
}
